mod support;

use support::{TestContext, new_server, replace, secret, unavailable};
use tunneldesk::{app_state::AppState, error::ErrorCode, models::CredentialUpdate};

#[tokio::test]
async fn unavailable_credentials_do_not_block_non_secret_configuration() {
    let ctx = TestContext::new();
    let state = AppState::initialize_with_store(ctx.paths.clone(), || Err(unavailable()))
        .await
        .unwrap();
    assert_eq!(
        state.startup_report().credential_error,
        Some(ErrorCode::CredentialUnavailable)
    );
    let service = state.service();
    let server = service
        .save(new_server(CredentialUpdate::Keep))
        .await
        .unwrap()
        .value;
    assert_eq!(
        service.load_saved_secret(server.id).await.unwrap_err().code,
        ErrorCode::CredentialMissing
    );
    assert_eq!(
        service
            .save(new_server(replace("secret")))
            .await
            .unwrap_err()
            .code,
        ErrorCode::CredentialUnavailable
    );
    assert_eq!(service.list().await.unwrap().len(), 1);
    state.shutdown().await.unwrap();
}

#[test]
fn secret_debug_is_redacted() {
    assert_eq!(format!("{:?}", secret("sensitive-marker")), "[REDACTED]");
    assert!(!format!("{:?}", new_server(replace("sensitive-marker"))).contains("sensitive-marker"));
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
#[ignore = "Writes a temporary entry in the native OS credential store"]
fn native_store_roundtrip() {
    use tunneldesk::credentials::{CredentialNamespace, native_store};
    use uuid::Uuid;
    let mut store = native_store(CredentialNamespace::Probe).unwrap();
    let id = Uuid::new_v4();
    let value = secret(&Uuid::new_v4().to_string());
    store.put(id, &value).unwrap();
    let read = store.get(id);
    store.delete(id).unwrap();
    store.delete(id).unwrap();
    assert_eq!(read.unwrap().expose(), value.expose());
    assert_eq!(
        store.get(id).unwrap_err().code,
        ErrorCode::CredentialMissing
    );
}
