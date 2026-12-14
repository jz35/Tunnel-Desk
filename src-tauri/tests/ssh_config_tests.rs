use std::fs;

use tempfile::tempdir;
use tunneldesk::{
    models::{AuthMethod, JumpHostConfig},
    ssh_config::{
        JumpHostSuggestion, SshConfigUpsert, parse_ssh_config_file, scan_ssh_config_file,
        upsert_ssh_config_entry,
    },
};

#[test]
fn parses_hosts_defaults_includes_and_guards_cycles() {
    let dir = tempdir().unwrap();
    let home = dir.path();
    let ssh_dir = home.join(".ssh");
    let conf_d = ssh_dir.join("conf.d");
    fs::create_dir_all(&conf_d).unwrap();

    let included = conf_d.join("gpu.conf");
    fs::write(
        &included,
        r#"
Host gpu-a100
    HostName 10.20.30.40
    Port 2222
    User researcher
    IdentityFile "~/.ssh/id_gpu"
    ProxyJump bastion

Host *.corp.internal
    User corp-default
    Port 2200

Include ../config
"#,
    )
    .unwrap();

    let main_cfg = ssh_dir.join("config");
    fs::write(
        &main_cfg,
        r#"
# Comment line
Include conf.d/*.conf

Host box.corp.internal
    HostName=192.168.10.50

Host bastion
    HostName bastion.example.com
    User ops

Host *
    User fallback-user
    Port 22
    IdentityFile ~/.ssh/id_ed25519
"#,
    )
    .unwrap();

    let entries = parse_ssh_config_file(&main_cfg, &ssh_dir, Some(home)).unwrap();
    assert_eq!(entries.len(), 3);

    let gpu = &entries[0];
    assert_eq!(gpu.alias, "gpu-a100");
    assert_eq!(gpu.host, "10.20.30.40");
    assert_eq!(gpu.ssh_port, 2222);
    assert_eq!(gpu.username.as_deref(), Some("researcher"));
    assert_eq!(
        gpu.key_path.as_deref(),
        Some(ssh_dir.join("id_gpu").to_string_lossy().as_ref())
    );
    assert_eq!(gpu.proxy_jump.as_deref(), Some("bastion"));
    assert_eq!(
        gpu.jump_suggestion,
        Some(JumpHostSuggestion {
            host: "bastion.example.com".into(),
            ssh_port: 22,
            username: Some("ops".into()),
            key_path: Some(ssh_dir.join("id_ed25519").to_string_lossy().into_owned()),
        })
    );

    let corp = &entries[1];
    assert_eq!(corp.alias, "box.corp.internal");
    assert_eq!(corp.host, "192.168.10.50");
    assert_eq!(corp.ssh_port, 2200);
    assert_eq!(corp.username.as_deref(), Some("corp-default"));
    assert_eq!(
        corp.key_path.as_deref(),
        Some(ssh_dir.join("id_ed25519").to_string_lossy().as_ref())
    );

    let bastion = &entries[2];
    assert_eq!(bastion.alias, "bastion");
    assert_eq!(bastion.host, "bastion.example.com");
    assert_eq!(bastion.ssh_port, 22);
    assert_eq!(bastion.username.as_deref(), Some("ops"));
}

#[test]
fn parses_inline_proxy_jump_specifiers() {
    let dir = tempdir().unwrap();
    let home = dir.path();
    let ssh_dir = home.join(".ssh");
    fs::create_dir_all(&ssh_dir).unwrap();
    let cfg = ssh_dir.join("config");
    fs::write(
        &cfg,
        r#"
Host direct-jump
    HostName 10.0.0.8
    User gpu
    ProxyJump alice@jump.example.com:2202
"#,
    )
    .unwrap();

    let entries = parse_ssh_config_file(&cfg, &ssh_dir, Some(home)).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].jump_suggestion,
        Some(JumpHostSuggestion {
            host: "jump.example.com".into(),
            ssh_port: 2202,
            username: Some("alice".into()),
            key_path: None,
        })
    );
}

#[test]
fn scan_ssh_config_file_rejects_missing_path() {
    let dir = tempdir().unwrap();
    let missing = dir.path().join("nonexistent");
    assert!(scan_ssh_config_file(&missing, &[]).is_err());
}

#[test]
fn upsert_creates_new_ssh_config_and_handles_non_ascii_alias_and_jump_host() {
    let dir = tempdir().unwrap();
    let cfg = dir.path().join(".ssh").join("config");
    let key_path = dir.path().join(".ssh").join("id_ed25519");

    let res = upsert_ssh_config_entry(
        &cfg,
        &SshConfigUpsert {
            preferred_alias: "实验室服务器".into(),
            host: "10.1.2.3".into(),
            ssh_port: 2222,
            username: "root".into(),
            key_path: key_path.clone(),
            jump_host: Some(JumpHostConfig {
                host: "bastion.lab".into(),
                ssh_port: 22,
                username: "jump".into(),
                auth_method: AuthMethod::Agent,
                key_path: None,
            }),
            remote_port: 17892,
        },
    )
    .unwrap();
    assert!(res.updated);
    assert!(!res.remote_forward_conflict);
    assert_eq!(res.alias, "root-10.1.2.3");

    let text = fs::read_to_string(&cfg).unwrap();
    assert!(text.contains("Host root-10.1.2.3"));
    assert!(text.contains("HostName 10.1.2.3"));
    assert!(text.contains("Port 2222"));
    assert!(text.contains("User root"));
    assert!(text.contains("IdentitiesOnly yes"));
    assert!(text.contains("ProxyJump jump@bastion.lab:22"));

    let entries = parse_ssh_config_file(&cfg, cfg.parent().unwrap(), Some(dir.path())).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].alias, "root-10.1.2.3");
}

#[test]
fn upsert_updates_matching_host_in_place_creates_backup_and_detects_remote_forward() {
    let dir = tempdir().unwrap();
    let ssh_dir = dir.path().join(".ssh");
    fs::create_dir_all(&ssh_dir).unwrap();
    let cfg = ssh_dir.join("config");
    let original = "\
# Personal config
Host fyp-server01
    HostName 10.20.30.40
    User root
    RemoteForward 17892 127.0.0.1:7892
    ServerAliveInterval 60
";
    fs::write(&cfg, original).unwrap();

    let key_path = ssh_dir.join("id_ed25519");
    let res = upsert_ssh_config_entry(
        &cfg,
        &SshConfigUpsert {
            preferred_alias: "My Lab".into(),
            host: "10.20.30.40".into(),
            ssh_port: 22,
            username: "root".into(),
            key_path: key_path.clone(),
            jump_host: None,
            remote_port: 17892,
        },
    )
    .unwrap();

    assert!(res.updated);
    assert!(res.remote_forward_conflict);
    assert_eq!(res.alias, "fyp-server01");
    assert_eq!(
        fs::read_to_string(ssh_dir.join("config.bak.tunneldesk")).unwrap(),
        original
    );
    let updated = fs::read_to_string(&cfg).unwrap();
    assert!(updated.contains("ServerAliveInterval 60"));
    assert!(updated.contains("IdentityFile "));
    assert!(updated.contains("IdentitiesOnly yes"));

    // Idempotent second run should report updated = false
    let res2 = upsert_ssh_config_entry(
        &cfg,
        &SshConfigUpsert {
            preferred_alias: "My Lab".into(),
            host: "10.20.30.40".into(),
            ssh_port: 22,
            username: "root".into(),
            key_path,
            jump_host: None,
            remote_port: 17892,
        },
    )
    .unwrap();
    assert!(!res2.updated);
    assert!(res2.remote_forward_conflict);
}
