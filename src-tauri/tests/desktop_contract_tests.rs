use tunneldesk::{
    events::{ConnectionSnapshot, ConnectionState, Health, TrafficSnapshot},
    models::{AuthMethod, ProxyConfig, ServerDraft, ServerView},
};
use uuid::Uuid;

#[test]
fn desktop_serializes_large_sequence_exactly_and_flattens_configuration() {
    let id = Uuid::new_v4();
    let status = ConnectionSnapshot {
        server_id: id,
        operation_id: Some(Uuid::new_v4()),
        attempt_id: 2,
        seq: u64::MAX,
        state: ConnectionState::Connected,
        health: Health::Unverified,
        connected_at: None,
        last_error: None,
        failure_stage: None,
        retry_at: None,
        checked_at: None,
        checked_target: None,
        check_outcome: None,
        health_stale: false,
        cleanup: None,
        pending_host_key: None,
        remote_env_status: None,
        key_setup_status: None,
    };
    let encoded = serde_json::to_value(status).unwrap();
    assert_eq!(encoded["seq"], u64::MAX.to_string());
    assert_eq!(encoded["attemptId"], 2);
    assert_eq!(encoded["health"], "unverified");
    let config = ServerView {
        id,
        revision: 5,
        draft: ServerDraft {
            name: "Test".into(),
            host: "example.test".into(),
            ssh_port: 22,
            username: "test".into(),
            auth_method: AuthMethod::PrivateKey,
            key_path: None,
            jump_host: None,
            proxy: ProxyConfig::default(),
            remote_port: 17893,
            auto_reconnect: true,
            sync_remote_env: false,
            auto_setup_ssh_key: false,
        },
        has_saved_credential: true,
        created_at: String::new(),
        updated_at: String::new(),
    };
    let encoded = serde_json::to_value(config).unwrap();
    assert_eq!(encoded["authMethod"], "privateKey");
    assert_eq!(encoded["remotePort"], 17893);
    assert_eq!(encoded["hasSavedCredential"], true);
    assert!(encoded.get("draft").is_none());
    assert!(encoded.get("credentialRef").is_none());
    assert!(encoded.get("secret").is_none());
}

#[test]
fn traffic_snapshot_serializes_byte_totals_as_strings_and_rates_as_numbers() {
    let traffic = TrafficSnapshot {
        server_id: Uuid::new_v4(),
        operation_id: Uuid::new_v4(),
        bytes_up: u64::MAX,
        bytes_down: 1024,
        rate_up_bps: 2048,
        rate_down_bps: 4096,
        active_channels: 3,
        sampled_at: "2026-12-13T00:00:00Z".into(),
    };
    let encoded = serde_json::to_value(traffic).unwrap();
    assert_eq!(encoded["bytesUp"], u64::MAX.to_string());
    assert_eq!(encoded["bytesDown"], "1024");
    assert_eq!(encoded["rateUpBps"], 2048);
    assert_eq!(encoded["rateDownBps"], 4096);
    assert_eq!(encoded["activeChannels"], 3);
}
