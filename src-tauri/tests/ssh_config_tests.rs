use std::fs;

use tempfile::tempdir;
use tunneldesk::ssh_config::{
    JumpHostSuggestion, parse_ssh_config_file, scan_ssh_config_file,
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
