mod support;

use support::{TestContext, new_server, replace};
use tunneldesk::{
    error::ErrorCode,
    models::{AppSettings, CredentialUpdate},
};

#[tokio::test]
async fn config_survives_reopen_and_migration_is_repeatable() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let service = app.service();
    let defaults = service.get_settings().await.unwrap();
    assert_eq!(defaults, AppSettings::default());
    let created = service
        .save(new_server(CredentialUpdate::Keep))
        .await
        .unwrap()
        .value;
    assert_eq!(created.draft.host, "server.example");
    let mut settings = defaults;
    settings.close_to_tray = false;
    let settings = service.save_settings(settings).await.unwrap();
    app.shutdown().await.unwrap();

    let app = ctx.open().await;
    assert_eq!(app.service().list().await.unwrap(), vec![created]);
    assert_eq!(app.service().get_settings().await.unwrap(), settings);
    app.shutdown().await.unwrap();
    let db = rusqlite::Connection::open(ctx.paths.database_path()).unwrap();
    let versions: i64 = db
        .query_row("SELECT count(*) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(versions, 2);
}

#[tokio::test]
async fn migration_from_v1_preserves_configuration_and_creates_backup() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let created = app
        .service()
        .save(new_server(replace("migration-secret")))
        .await
        .unwrap()
        .value;
    app.shutdown().await.unwrap();
    let path = ctx.paths.database_path();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("DROP TABLE trusted_host_keys; DELETE FROM schema_migrations WHERE version=2; PRAGMA user_version=1;").unwrap();
    drop(conn);

    let app = ctx.open().await;
    assert_eq!(app.service().get(created.id).await.unwrap(), created);
    assert_eq!(
        app.service()
            .load_saved_secret(created.id)
            .await
            .unwrap()
            .expose(),
        "migration-secret"
    );
    app.shutdown().await.unwrap();
    let backups = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|file| {
            file.file_name()
                .to_string_lossy()
                .starts_with("tunneldesk.v1-")
        })
        .count();
    assert_eq!(backups, 1);
}

#[tokio::test]
async fn newer_schema_is_rejected_and_left_intact() {
    let ctx = TestContext::new();
    let path = ctx.paths.database_path();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);
    let before = std::fs::read(&path).unwrap();
    let error = tunneldesk::storage::Storage::open(path.clone())
        .await
        .err()
        .unwrap();
    assert_eq!(error.code, ErrorCode::SchemaTooNew);
    assert_eq!(std::fs::read(path).unwrap(), before);
}

#[tokio::test]
async fn failed_server_deletion_rolls_back_the_cleanup_record() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let service = app.service();
    let created = service
        .save(new_server(replace("retained")))
        .await
        .unwrap()
        .value;
    let db = rusqlite::Connection::open(ctx.paths.database_path()).unwrap();
    db.execute_batch("CREATE TRIGGER refuse_delete BEFORE DELETE ON servers BEGIN SELECT RAISE(ABORT, 'fixture'); END;").unwrap();
    assert!(service.delete(created.id, created.revision).await.is_err());
    assert_eq!(service.get(created.id).await.unwrap(), created);
    assert_eq!(service.pending_cleanup_count().await.unwrap(), 0);
    assert_eq!(
        service
            .load_saved_secret(created.id)
            .await
            .unwrap()
            .expose(),
        "retained"
    );
    app.shutdown().await.unwrap();
}

#[test]
fn configuration_rejects_unsafe_addresses_and_invalid_ports() {
    let mut draft = new_server(CredentialUpdate::Keep).draft;
    draft.host = "ssh://server.example".into();
    assert_eq!(
        draft.clone().validate().unwrap_err().to_public().field,
        Some("host")
    );
    draft.host = "2001:db8::1".into();
    draft.remote_port = 443;
    assert_eq!(
        draft.clone().validate().unwrap_err().to_public().field,
        Some("remotePort")
    );
    draft.remote_port = 17892;
    draft.proxy.loopback_host = "192.0.2.1".into();
    assert_eq!(
        draft.validate().unwrap_err().to_public().field,
        Some("loopbackHost")
    );

    for invalid in [
        "http://example.com",
        "https://user@example.com",
        "https://@example.com",
        "https://example.com/#abc",
        "https:/example.com",
    ] {
        let settings = AppSettings {
            diagnostic_url: invalid.into(),
            ..AppSettings::default()
        };
        assert_eq!(
            settings.validate().unwrap_err().to_public().field,
            Some("diagnosticUrl")
        );
    }
    let settings = AppSettings {
        diagnostic_url: "https://example.com/path?q=a@b".into(),
        ..AppSettings::default()
    };
    assert!(settings.validate().is_ok());
}
