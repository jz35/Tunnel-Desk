mod support;

use std::sync::Arc;

use support::{TestContext, new_server, replace};
use tunneldesk::{
    app_state::{AppPaths, AppState},
    error::ErrorCode,
    models::CredentialUpdate,
};

#[tokio::test]
async fn second_process_cannot_open_data_directory() {
    const CHILD_ENV: &str = "TUNNELDESK_P1_TEST_LOCK_CHILD";
    if let Some(path) = std::env::var_os(CHILD_ENV) {
        let paths = AppPaths::from_directory(std::path::PathBuf::from(path)).unwrap();
        let error = AppState::initialize(paths).await.err().unwrap();
        assert_eq!(error.code, ErrorCode::DataDirectoryInUse);
        return;
    }
    let ctx = TestContext::new();
    let state = ctx.open().await;
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "second_process_cannot_open_data_directory"])
        .env(CHILD_ENV, ctx.directory.path())
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stdout)
    );
    state.shutdown().await.unwrap();
    ctx.open().await.shutdown().await.unwrap();
}

#[tokio::test]
async fn shutdown_drains_accepted_work() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let (entered, resume) = ctx.vault.pause_put();
    let service = Arc::clone(app.service());
    let writer =
        tokio::spawn(async move { service.save(new_server(replace("finish-on-exit"))).await });
    entered.await.unwrap();
    let service = Arc::clone(app.service());
    let shutdown = app.shutdown();
    tokio::pin!(shutdown);
    assert!(
        tokio::time::timeout(std::time::Duration::ZERO, shutdown.as_mut())
            .await
            .is_err()
    );
    let error = service
        .save(new_server(CredentialUpdate::Keep))
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::AppClosing);
    resume.send(()).unwrap();
    assert!(writer.await.unwrap().is_ok());
    shutdown.await.unwrap();
    let app = ctx.open().await;
    let server = app.service().list().await.unwrap().pop().unwrap();
    assert_eq!(
        app.service()
            .load_saved_secret(server.id)
            .await
            .unwrap()
            .expose(),
        "finish-on-exit"
    );
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn partial_initialization_releases_lock() {
    let ctx = TestContext::new();
    let db = rusqlite::Connection::open(ctx.paths.database_path()).unwrap();
    db.pragma_update(None, "user_version", 99).unwrap();
    let error = AppState::initialize(ctx.paths.clone()).await.err().unwrap();
    assert_eq!(error.code, ErrorCode::SchemaTooNew);
    db.pragma_update(None, "user_version", 0).unwrap();
    drop(db);
    ctx.open().await.shutdown().await.unwrap();
}
