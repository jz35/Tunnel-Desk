mod support;

use std::sync::Arc;

use support::{TestContext, new_server, replace, secret};
use tunneldesk::{
    credentials::CredentialStore,
    error::ErrorCode,
    models::{CredentialUpdate, SaveServerInput, ServerView},
};
use uuid::Uuid;

fn edit(server: &ServerView, update: CredentialUpdate) -> SaveServerInput {
    SaveServerInput {
        id: Some(server.id),
        expected_revision: Some(server.revision),
        draft: server.draft.clone(),
        credential_update: update,
    }
}

#[tokio::test]
async fn replacement_keeps_old_secret_on_commit_failure() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let service = app.service();
    let created = service
        .save(new_server(replace("old-password")))
        .await
        .unwrap()
        .value;
    let conn = rusqlite::Connection::open(ctx.paths.database_path()).unwrap();
    conn.execute_batch("CREATE TRIGGER fail_save BEFORE UPDATE ON servers BEGIN SELECT RAISE(ABORT, 'fixture'); END;").unwrap();
    assert!(
        service
            .save(edit(&created, replace("new-password")))
            .await
            .is_err()
    );
    assert_eq!(service.get(created.id).await.unwrap(), created);
    assert_eq!(
        service
            .load_saved_secret(created.id)
            .await
            .unwrap()
            .expose(),
        "old-password"
    );
    assert_eq!(ctx.vault.count(), 1);
    assert_eq!(service.pending_cleanup_count().await.unwrap(), 0);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn partial_credential_write_rolls_back_without_creating_configuration() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    ctx.vault.fail_after_put();
    assert_eq!(
        app.service()
            .save(new_server(replace("partial")))
            .await
            .unwrap_err()
            .code,
        ErrorCode::CredentialUnavailable
    );
    assert_eq!(ctx.vault.count(), 0);
    assert_eq!(app.service().pending_cleanup_count().await.unwrap(), 0);
    assert!(app.service().list().await.unwrap().is_empty());
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn restart_recovers_staged_and_ready_jobs() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let created = app
        .service()
        .save(new_server(replace("to-delete")))
        .await
        .unwrap()
        .value;
    ctx.vault.fail_delete(true);
    let outcome = app
        .service()
        .delete(created.id, created.revision)
        .await
        .unwrap();
    assert!(outcome.cleanup_pending);
    assert!(app.service().list().await.unwrap().is_empty());
    app.shutdown().await.unwrap();

    let conn = rusqlite::Connection::open(ctx.paths.database_path()).unwrap();
    let mut vault = ctx.vault.clone();
    for (state, present) in [("Staged", true), ("Staged", false), ("Ready", false)] {
        let id = Uuid::new_v4();
        conn.execute("INSERT INTO credential_cleanup_jobs (credential_ref,state,created_at) VALUES (?1,?2,'fixture')", [id.to_string(), state.into()]).unwrap();
        if present {
            vault.put(id, &secret("uncommitted")).unwrap();
        }
    }
    drop(conn);
    ctx.vault.fail_delete(false);
    let app = ctx.open().await;
    assert_eq!(app.startup_report().pending_cleanup_count, 0);
    assert_eq!(ctx.vault.count(), 0);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn cleanup_rechecks_live_references() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let created = app
        .service()
        .save(new_server(replace("keep-me")))
        .await
        .unwrap()
        .value;
    let conn = rusqlite::Connection::open(ctx.paths.database_path()).unwrap();
    conn.execute("INSERT INTO credential_cleanup_jobs (credential_ref,state,created_at) SELECT credential_ref,'Ready','fixture' FROM servers", []).unwrap();
    assert_eq!(app.service().retry_cleanup().await.unwrap(), 1);
    assert_eq!(
        app.service()
            .load_saved_secret(created.id)
            .await
            .unwrap()
            .expose(),
        "keep-me"
    );
    let forgotten = app
        .service()
        .forget_credentials(created.id, created.revision)
        .await
        .unwrap();
    assert!(!forgotten.cleanup_pending && !forgotten.value.has_saved_credential);
    assert_eq!(ctx.vault.count(), 0);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn concurrent_updates_have_one_winner() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let service = app.service();
    let created = service
        .save(new_server(CredentialUpdate::Keep))
        .await
        .unwrap()
        .value;
    let a = edit(&created, replace("left"));
    let b = edit(&created, replace("right"));
    let (a, b) = tokio::join!(service.save(a), service.save(b));
    let loser = match (a, b) {
        (Ok(winner), Err(loser)) | (Err(loser), Ok(winner)) => {
            assert_eq!(winner.value.revision, 2);
            loser
        }
        other => panic!("expected one successful update: {other:?}"),
    };
    assert_eq!(loser.code, ErrorCode::RevisionConflict);
    assert_eq!(ctx.vault.count(), 1);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn dropping_the_caller_does_not_expose_a_staged_credential_to_cleanup() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let (entered, resume) = ctx.vault.pause_put();
    let service = Arc::clone(app.service());
    let caller = tokio::spawn(async move { service.save(new_server(replace("in-flight"))).await });
    entered.await.unwrap();
    caller.abort();
    let service = Arc::clone(app.service());
    let cleanup = service.retry_cleanup();
    tokio::pin!(cleanup);
    assert!(
        tokio::time::timeout(std::time::Duration::ZERO, cleanup.as_mut())
            .await
            .is_err()
    );
    assert_eq!(ctx.vault.count(), 1);
    resume.send(()).unwrap();
    assert_eq!(cleanup.await.unwrap(), 0);
    let saved = service.list().await.unwrap().pop().unwrap();
    assert_eq!(
        service.load_saved_secret(saved.id).await.unwrap().expose(),
        "in-flight"
    );
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn identity_change_requires_credential_decision_and_secret_is_never_serialized() {
    const MARKER: &str = "test-secret-should-not-appear-4df11fd";
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let created = app
        .service()
        .save(new_server(replace(MARKER)))
        .await
        .unwrap()
        .value;
    let mut change = edit(&created, CredentialUpdate::Keep);
    change.draft.username = "new-user".into();
    let error = app.service().save(change).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::CredentialDecisionRequired);
    let json = serde_json::to_string(&created).unwrap();
    assert!(!json.contains(MARKER) && !json.contains("credentialRef"));
    assert!(
        !serde_json::to_string(&error.to_public())
            .unwrap()
            .contains(MARKER)
    );
    app.shutdown().await.unwrap();
    for entry in std::fs::read_dir(ctx.directory.path()).unwrap() {
        let entry = entry.unwrap();
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with("tunneldesk.sqlite3")
        {
            continue;
        }
        let bytes = std::fs::read(entry.path()).unwrap();
        assert!(
            !bytes
                .windows(MARKER.len())
                .any(|window| window == MARKER.as_bytes())
        );
    }
}
