mod support;

use support::{TestContext, new_server, replace};
use tunneldesk::{
    error::ErrorCode,
    models::{AppSettings, AuthMethod, CredentialUpdate, JumpHostConfig},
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
    settings.no_proxy = "localhost,127.0.0.1,10.0.0.0/8".into();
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
    assert_eq!(versions, 6);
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
    conn.execute_batch("DROP TABLE trusted_host_keys; ALTER TABLE settings DROP COLUMN no_proxy; DELETE FROM schema_migrations WHERE version>=2; PRAGMA user_version=1;").unwrap();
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
async fn migration_from_v2_adds_default_no_proxy() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    app.shutdown().await.unwrap();
    let path = ctx.paths.database_path();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("ALTER TABLE settings DROP COLUMN no_proxy; DELETE FROM schema_migrations WHERE version>=3; PRAGMA user_version=2;").unwrap();
    drop(conn);

    let app = ctx.open().await;
    let settings = app.service().get_settings().await.unwrap();
    assert_eq!(settings.no_proxy, "localhost,127.0.0.1,::1");
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn migration_from_v3_adds_agent_auth_and_roundtrips_agent_server() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    app.shutdown().await.unwrap();
    let path = ctx.paths.database_path();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("DELETE FROM schema_migrations WHERE version>=4; PRAGMA user_version=3;")
        .unwrap();
    drop(conn);

    let app = ctx.open().await;
    let mut input = new_server(CredentialUpdate::Keep);
    input.draft.auth_method = AuthMethod::Agent;
    input.draft.key_path = None;
    let saved = app.service().save(input).await.unwrap().value;
    assert_eq!(saved.draft.auth_method, AuthMethod::Agent);
    assert_eq!(saved.draft.key_path, None);
    app.shutdown().await.unwrap();

    let app = ctx.open().await;
    let reloaded = app.service().get(saved.id).await.unwrap();
    assert_eq!(reloaded.draft.auth_method, AuthMethod::Agent);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn migration_from_v4_adds_jump_host_and_roundtrips_config() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    app.shutdown().await.unwrap();
    let path = ctx.paths.database_path();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "ALTER TABLE servers DROP COLUMN jump_host;
         ALTER TABLE servers DROP COLUMN jump_port;
         ALTER TABLE servers DROP COLUMN jump_username;
         ALTER TABLE servers DROP COLUMN jump_auth_method;
         ALTER TABLE servers DROP COLUMN jump_key_path;
         ALTER TABLE servers DROP COLUMN sync_remote_env;
         ALTER TABLE servers DROP COLUMN auto_setup_ssh_key;
         DELETE FROM schema_migrations WHERE version>=5;
         PRAGMA user_version=4;",
    )
    .unwrap();
    drop(conn);

    let app = ctx.open().await;
    let mut input = new_server(CredentialUpdate::Keep);
    input.draft.jump_host = Some(JumpHostConfig {
        host: "Bastion.Corp".into(),
        ssh_port: 2222,
        username: "jumpuser".into(),
        auth_method: AuthMethod::Agent,
        key_path: None,
    });
    let saved = app.service().save(input).await.unwrap().value;
    let jump = saved.draft.jump_host.as_ref().unwrap();
    assert_eq!(jump.host, "bastion.corp");
    assert_eq!(jump.ssh_port, 2222);
    assert_eq!(jump.username, "jumpuser");
    assert_eq!(jump.auth_method, AuthMethod::Agent);
    app.shutdown().await.unwrap();

    let app = ctx.open().await;
    let reloaded = app.service().get(saved.id).await.unwrap();
    assert_eq!(reloaded.draft.jump_host, saved.draft.jump_host);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn migration_from_v5_adds_remote_env_and_key_setup_flags() {
    let ctx = TestContext::new();
    let app = ctx.open().await;
    let existing = app
        .service()
        .save(new_server(CredentialUpdate::Keep))
        .await
        .unwrap()
        .value;
    app.shutdown().await.unwrap();

    let path = ctx.paths.database_path();
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "ALTER TABLE servers DROP COLUMN sync_remote_env;
         ALTER TABLE servers DROP COLUMN auto_setup_ssh_key;
         DELETE FROM schema_migrations WHERE version>=6;
         PRAGMA user_version=5;",
    )
    .unwrap();
    drop(conn);

    let app = ctx.open().await;
    let migrated = app.service().get(existing.id).await.unwrap();
    assert!(!migrated.draft.sync_remote_env);
    assert!(!migrated.draft.auto_setup_ssh_key);

    let mut input = new_server(CredentialUpdate::Keep);
    input.draft.sync_remote_env = true;
    input.draft.auto_setup_ssh_key = true;
    let saved = app.service().save(input).await.unwrap().value;
    assert!(saved.draft.sync_remote_env);
    assert!(saved.draft.auto_setup_ssh_key);
    app.shutdown().await.unwrap();

    let app = ctx.open().await;
    let reloaded = app.service().get(saved.id).await.unwrap();
    assert!(reloaded.draft.sync_remote_env);
    assert!(reloaded.draft.auto_setup_ssh_key);
    app.shutdown().await.unwrap();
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
        draft.clone().validate().unwrap_err().to_public().field,
        Some("loopbackHost")
    );
    draft.proxy.loopback_host = "127.0.0.1".into();
    draft.auth_method = AuthMethod::Agent;
    draft.key_path = Some(std::path::PathBuf::from("C:\\keys\\id_ed25519"));
    assert_eq!(
        draft.clone().validate().unwrap_err().to_public().field,
        Some("keyPath")
    );
    draft.key_path = None;
    draft.jump_host = Some(JumpHostConfig {
        host: "bastion.example".into(),
        ssh_port: 22,
        username: "jump".into(),
        auth_method: AuthMethod::Password,
        key_path: None,
    });
    assert_eq!(
        draft.clone().validate().unwrap_err().to_public().field,
        Some("jumpAuthMethod")
    );
    draft.jump_host = Some(JumpHostConfig {
        host: "ssh://bastion.example".into(),
        ssh_port: 22,
        username: "jump".into(),
        auth_method: AuthMethod::Agent,
        key_path: None,
    });
    assert_eq!(
        draft.clone().validate().unwrap_err().to_public().field,
        Some("jumpHost")
    );
    draft.jump_host = Some(JumpHostConfig {
        host: "BASTION.Example".into(),
        ssh_port: 22,
        username: "jump".into(),
        auth_method: AuthMethod::Agent,
        key_path: None,
    });
    assert_eq!(
        draft.clone().validate().unwrap().jump_host.unwrap().host,
        "bastion.example"
    );
    draft.jump_host = None;
    assert!(draft.validate().is_ok());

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
        no_proxy: "localhost, 10.0.0.0/8, *.corp.local".into(),
        ..AppSettings::default()
    };
    let validated = settings.validate().unwrap();
    assert_eq!(validated.no_proxy, "localhost,10.0.0.0/8,*.corp.local");

    let bad_no_proxy = AppSettings {
        no_proxy: "localhost;whoami".into(),
        ..AppSettings::default()
    };
    assert_eq!(
        bad_no_proxy.validate().unwrap_err().to_public().field,
        Some("noProxy")
    );

    let mut tilde_draft = new_server(CredentialUpdate::Keep).draft;
    tilde_draft.auth_method = AuthMethod::PrivateKey;
    tilde_draft.key_path = Some(std::path::PathBuf::from("~/.ssh/id_ed25519"));
    let validated_tilde = tilde_draft.validate().unwrap();
    let expanded = validated_tilde.key_path.unwrap();
    assert!(expanded.is_absolute());
    assert!(expanded.ends_with("id_ed25519"));
}
