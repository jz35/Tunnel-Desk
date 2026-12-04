CREATE TABLE servers (
    id TEXT PRIMARY KEY NOT NULL,
    revision INTEGER NOT NULL CHECK (revision BETWEEN 1 AND 4294967295),
    name TEXT NOT NULL,
    host TEXT NOT NULL,
    ssh_port INTEGER NOT NULL CHECK (ssh_port BETWEEN 1 AND 65535),
    username TEXT NOT NULL,
    auth_method TEXT NOT NULL CHECK (auth_method IN ('password', 'privateKey')),
    key_path TEXT,
    proxy_host TEXT NOT NULL,
    proxy_port INTEGER NOT NULL CHECK (proxy_port BETWEEN 1 AND 65535),
    proxy_protocol TEXT NOT NULL CHECK (proxy_protocol IN ('http', 'socks5')),
    remote_port INTEGER NOT NULL CHECK (remote_port BETWEEN 1024 AND 65535),
    auto_reconnect INTEGER NOT NULL CHECK (auto_reconnect IN (0,1)),
    credential_ref TEXT UNIQUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK ((auth_method = 'privateKey' AND key_path IS NOT NULL) OR
           (auth_method = 'password' AND key_path IS NULL))
);

CREATE TABLE settings (
    singleton_id INTEGER PRIMARY KEY CHECK (singleton_id = 1),
    revision INTEGER NOT NULL CHECK (revision BETWEEN 1 AND 4294967295),
    close_to_tray INTEGER NOT NULL CHECK (close_to_tray IN (0,1)),
    proxy_host TEXT NOT NULL,
    proxy_port INTEGER NOT NULL CHECK (proxy_port BETWEEN 1 AND 65535),
    proxy_protocol TEXT NOT NULL CHECK (proxy_protocol IN ('http', 'socks5')),
    diagnostic_url TEXT NOT NULL
);

CREATE TABLE credential_cleanup_jobs (
    credential_ref TEXT PRIMARY KEY NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('Staged', 'Ready')),
    operation_id TEXT,
    attempt_count INTEGER NOT NULL DEFAULT 0,
    last_error_code TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX credential_cleanup_ready ON credential_cleanup_jobs (state, attempt_count, created_at);

CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);
