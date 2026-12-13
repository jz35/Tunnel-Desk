CREATE TABLE servers_new (
    id TEXT PRIMARY KEY NOT NULL,
    revision INTEGER NOT NULL CHECK (revision BETWEEN 1 AND 4294967295),
    name TEXT NOT NULL,
    host TEXT NOT NULL,
    ssh_port INTEGER NOT NULL CHECK (ssh_port BETWEEN 1 AND 65535),
    username TEXT NOT NULL,
    auth_method TEXT NOT NULL CHECK (auth_method IN ('password', 'privateKey', 'agent')),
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
           (auth_method != 'privateKey' AND key_path IS NULL))
);

INSERT INTO servers_new
SELECT id, revision, name, host, ssh_port, username, auth_method, key_path,
       proxy_host, proxy_port, proxy_protocol, remote_port, auto_reconnect,
       credential_ref, created_at, updated_at
FROM servers;

DROP TABLE servers;
ALTER TABLE servers_new RENAME TO servers;
