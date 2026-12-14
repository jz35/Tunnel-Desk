use std::{fs::File, path::PathBuf, sync::Arc, thread};

use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::sync::{Mutex, mpsc, oneshot};
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult, ErrorCode},
    host_keys::{Endpoint, HostKey},
    models::{
        AppSettings, AuthMethod, JumpHostConfig, ProxyConfig, ProxyProtocol, Revision, ServerDraft,
        ServerId, ServerRecord, ServerView,
    },
};

const SCHEMA_VERSION: u32 = 6;
const SERVER_COLUMNS: &str = "id, revision, name, host, ssh_port, username, auth_method, key_path, proxy_host, proxy_port, proxy_protocol, remote_port, auto_reconnect, credential_ref, created_at, updated_at, jump_host, jump_port, jump_username, jump_auth_method, jump_key_path, sync_remote_env, auto_setup_ssh_key";
const CLEANUP_BATCH: u32 = 20;

type Job<T> = Box<dyn FnOnce(&mut T) + Send>;

pub(crate) struct Worker<T> {
    sender: Mutex<Option<mpsc::Sender<Job<T>>>>,
    thread: Mutex<Option<thread::JoinHandle<()>>>,
}

impl<T: 'static> Worker<T> {
    pub(crate) async fn start(
        name: &str,
        initialize: impl FnOnce() -> AppResult<T> + Send + 'static,
        lease: Option<Arc<File>>,
    ) -> AppResult<Self> {
        let (sender, mut receiver) = mpsc::channel::<Job<T>>(64);
        let (ready, initialized) = oneshot::channel();
        let thread = thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _lease = lease;
                match initialize() {
                    Ok(mut state) => {
                        if ready.send(Ok(())).is_ok() {
                            while let Some(job) = receiver.blocking_recv() {
                                job(&mut state);
                            }
                        }
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error));
                    }
                }
            })
            .map_err(|_| AppError::new(ErrorCode::Storage, "Failed to start background worker"))?;
        let worker = Self {
            sender: Mutex::new(Some(sender)),
            thread: Mutex::new(Some(thread)),
        };
        let result = initialized
            .await
            .unwrap_or_else(|_| Err(AppError::closing()));
        if let Err(error) = result {
            let _ = worker.close().await;
            return Err(error);
        }
        Ok(worker)
    }

    pub(crate) async fn call<R: Send + 'static>(
        &self,
        run: impl FnOnce(&mut T) -> AppResult<R> + Send + 'static,
    ) -> AppResult<R> {
        let (answer, result) = oneshot::channel();
        self.sender
            .lock()
            .await
            .as_ref()
            .ok_or_else(AppError::closing)?
            .send(Box::new(move |state| {
                let _ = answer.send(run(state));
            }))
            .await
            .map_err(|_| AppError::closing())?;
        result.await.map_err(|_| AppError::closing())?
    }

    pub(crate) async fn close(&self) -> AppResult<()> {
        self.sender.lock().await.take();
        let mut thread = self.thread.lock().await;
        if let Some(thread) = thread.take() {
            tokio::task::spawn_blocking(move || thread.join())
                .await
                .map_err(|_| worker_shutdown_error())?
                .map_err(|_| worker_shutdown_error())?;
        }
        Ok(())
    }
}

fn worker_shutdown_error() -> AppError {
    AppError::new(
        ErrorCode::Storage,
        "A background worker did not shut down cleanly",
    )
}

pub struct Storage(Worker<Connection>);

impl Storage {
    pub async fn open(path: PathBuf) -> AppResult<Self> {
        Self::open_with_lease(path, None).await
    }

    pub(crate) async fn open_with_lease(
        path: PathBuf,
        lease: Option<Arc<File>>,
    ) -> AppResult<Self> {
        Worker::start(
            "tunneldesk-sqlite",
            move || {
                let mut conn = Connection::open(&path)?;
                conn.busy_timeout(std::time::Duration::from_secs(3))?;
                let version: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
                if version > SCHEMA_VERSION {
                    return Err(AppError::new(
                        ErrorCode::SchemaTooNew,
                        "The database requires a newer version of TunnelDesk",
                    ));
                }
                conn.pragma_update(None, "foreign_keys", "ON")?;
                conn.pragma_update(None, "journal_mode", "DELETE")?;
                conn.pragma_update(None, "synchronous", "FULL")?;
                migrate(&mut conn, &path, version)?;
                Ok(conn)
            },
            lease,
        )
        .await
        .map(Self)
    }

    pub async fn list_servers(&self) -> AppResult<Vec<ServerRecord>> {
        self.0
            .call(|conn| {
                let mut stmt = conn.prepare(&format!(
                    "SELECT {SERVER_COLUMNS} FROM servers ORDER BY created_at, id"
                ))?;
                let rows = stmt.query_map([], parse_server)?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            })
            .await
    }

    pub async fn get_server(&self, id: ServerId) -> AppResult<ServerRecord> {
        self.0.call(move |conn| get_server(conn, id)).await
    }

    pub(crate) async fn save_server_tx(
        &self,
        id: ServerId,
        expected: Option<Revision>,
        draft: ServerDraft,
        credential_ref: Option<Uuid>,
    ) -> AppResult<ServerRecord> {
        self.0.call(move |conn| {
            let tx = conn.transaction()?;
            let old = match expected {
                Some(revision) => Some(check_revision(&tx, id, revision)?),
                None => None,
            };
            let old_ref = old.as_ref().and_then(|r| r.credential_ref);
            let now = timestamp()?;
            let created_at = old.as_ref().map_or_else(|| now.clone(), |r| r.view.created_at.clone());
            let revision = match expected {
                Some(revision) => increment_revision(revision)?,
                None => 1,
            };
            let values = params![
                id.to_string(),
                revision,
                draft.name,
                draft.host,
                draft.ssh_port,
                draft.username,
                auth_name(draft.auth_method),
                draft.key_path.as_ref().and_then(|path| path.to_str()),
                draft.proxy.loopback_host,
                draft.proxy.port,
                protocol_name(draft.proxy.protocol),
                draft.remote_port,
                draft.auto_reconnect,
                credential_ref.map(|r| r.to_string()),
                created_at,
                now,
                draft.jump_host.as_ref().map(|jump| jump.host.as_str()),
                draft.jump_host.as_ref().map(|jump| jump.ssh_port),
                draft.jump_host.as_ref().map(|jump| jump.username.as_str()),
                draft.jump_host.as_ref().map(|jump| auth_name(jump.auth_method)),
                draft
                    .jump_host
                    .as_ref()
                    .and_then(|jump| jump.key_path.as_ref().and_then(|path| path.to_str())),
                draft.sync_remote_env,
                draft.auto_setup_ssh_key,
            ];
            if expected.is_some() {
                tx.execute("UPDATE servers SET revision=?2,name=?3,host=?4,ssh_port=?5,username=?6,auth_method=?7,key_path=?8,proxy_host=?9,proxy_port=?10,proxy_protocol=?11,remote_port=?12,auto_reconnect=?13,credential_ref=?14,created_at=?15,updated_at=?16,jump_host=?17,jump_port=?18,jump_username=?19,jump_auth_method=?20,jump_key_path=?21,sync_remote_env=?22,auto_setup_ssh_key=?23 WHERE id=?1", values)?;
            } else {
                tx.execute(&format!("INSERT INTO servers ({SERVER_COLUMNS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23)"), values)?;
            }
            if old_ref != credential_ref {
                if let Some(new_ref) = credential_ref {
                    let count = tx.execute("DELETE FROM credential_cleanup_jobs WHERE credential_ref=?1 AND state='Staged'", [new_ref.to_string()])?;
                    if count != 1 { return Err(AppError::new(ErrorCode::Storage, "The new credential was not staged")); }
                }
                if let Some(old_ref) = old_ref { queue_ready(&tx, old_ref, &now)?; }
            }
            let record = get_server(&tx, id)?;
            tx.commit()?;
            Ok(record)
        }).await
    }

    pub(crate) async fn delete_server_tx(&self, id: ServerId, expected: Revision) -> AppResult<()> {
        self.0
            .call(move |conn| {
                let tx = conn.transaction()?;
                let record = check_revision(&tx, id, expected)?;
                if let Some(reference) = record.credential_ref {
                    queue_ready(&tx, reference, &timestamp()?)?;
                }
                tx.execute("DELETE FROM servers WHERE id=?1", [id.to_string()])?;
                tx.commit()?;
                Ok(())
            })
            .await
    }

    pub async fn load_settings(&self) -> AppResult<AppSettings> {
        self.0.call(|conn| Ok(conn.query_row("SELECT revision,close_to_tray,proxy_host,proxy_port,proxy_protocol,diagnostic_url,no_proxy FROM settings WHERE singleton_id=1", [], |row| {
            Ok(AppSettings { revision: row.get(0)?, close_to_tray: row.get(1)?, default_proxy: parse_proxy(row, 2)?, diagnostic_url: row.get(5)?, no_proxy: row.get(6)? })
        })?)).await
    }

    pub(crate) async fn save_settings(&self, mut settings: AppSettings) -> AppResult<AppSettings> {
        self.0.call(move |conn| {
            let next = increment_revision(settings.revision)?;
            let count = conn.execute("UPDATE settings SET revision=?1,close_to_tray=?2,proxy_host=?3,proxy_port=?4,proxy_protocol=?5,diagnostic_url=?6,no_proxy=?7 WHERE singleton_id=1 AND revision=?8",
                params![next, settings.close_to_tray, settings.default_proxy.loopback_host, settings.default_proxy.port, protocol_name(settings.default_proxy.protocol), settings.diagnostic_url, settings.no_proxy, settings.revision])?;
            if count != 1 { return Err(AppError::conflict()); }
            settings.revision = next;
            Ok(settings)
        }).await
    }

    pub(crate) async fn stage_credential(&self, reference: Uuid, operation: Uuid) -> AppResult<()> {
        self.0.call(move |conn| {
            conn.execute("INSERT INTO credential_cleanup_jobs (credential_ref,state,operation_id,created_at) VALUES (?1,'Staged',?2,?3)", params![reference.to_string(), operation.to_string(), timestamp()?])?;
            Ok(())
        }).await
    }

    pub(crate) async fn mark_cleanup_ready(&self, reference: Uuid) -> AppResult<()> {
        self.0.call(move |conn| {
            conn.execute("UPDATE credential_cleanup_jobs SET state='Ready' WHERE credential_ref=?1 AND state='Staged'", [reference.to_string()])?;
            Ok(())
        }).await
    }

    pub(crate) async fn recover_staged_jobs(&self) -> AppResult<()> {
        self.0.call(|conn| {
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM credential_cleanup_jobs WHERE state='Staged' AND credential_ref IN (SELECT credential_ref FROM servers WHERE credential_ref IS NOT NULL)", [])?;
            tx.execute("UPDATE credential_cleanup_jobs SET state='Ready' WHERE state='Staged'", [])?;
            tx.commit()?;
            Ok(())
        }).await
    }

    pub(crate) async fn list_ready_cleanup(&self) -> AppResult<Vec<Uuid>> {
        self.0.call(|conn| {
            let mut stmt = conn.prepare("SELECT credential_ref FROM credential_cleanup_jobs WHERE state='Ready' ORDER BY attempt_count,created_at,credential_ref LIMIT ?1")?;
            let rows = stmt.query_map([CLEANUP_BATCH], |row| parse_uuid(row, 0))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        }).await
    }

    pub(crate) async fn is_credential_referenced(&self, reference: Uuid) -> AppResult<bool> {
        self.0
            .call(move |conn| {
                Ok(conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM servers WHERE credential_ref=?1)",
                    [reference.to_string()],
                    |r| r.get(0),
                )?)
            })
            .await
    }

    pub(crate) async fn record_cleanup_failure(
        &self,
        reference: Uuid,
        code: &'static str,
    ) -> AppResult<()> {
        self.0.call(move |conn| {
            conn.execute("UPDATE credential_cleanup_jobs SET attempt_count=MIN(attempt_count+1, 2147483647),last_error_code=?2 WHERE credential_ref=?1 AND state='Ready'", params![reference.to_string(), code])?;
            Ok(())
        }).await
    }

    pub(crate) async fn complete_cleanup(&self, reference: Uuid) -> AppResult<()> {
        self.0
            .call(move |conn| {
                conn.execute(
                    "DELETE FROM credential_cleanup_jobs WHERE credential_ref=?1 AND state='Ready'",
                    [reference.to_string()],
                )?;
                Ok(())
            })
            .await
    }

    pub async fn pending_cleanup_count(&self) -> AppResult<u32> {
        self.0
            .call(|conn| {
                Ok(
                    conn.query_row("SELECT COUNT(*) FROM credential_cleanup_jobs", [], |r| {
                        r.get(0)
                    })?,
                )
            })
            .await
    }

    pub async fn close(&self) -> AppResult<()> {
        self.0.close().await
    }

    pub(crate) async fn find_host_key(&self, endpoint: Endpoint) -> AppResult<Option<HostKey>> {
        self.0
            .call(move |conn| find_host_key(conn, &endpoint))
            .await
    }

    pub(crate) async fn compare_and_set_host_key(
        &self,
        endpoint: Endpoint,
        expected: Option<HostKey>,
        new: HostKey,
        stop: tokio_util::sync::CancellationToken,
    ) -> AppResult<()> {
        self.0.call(move |conn| {
            let tx = conn.transaction()?;
            let current = find_host_key(&tx, &endpoint)?;
            if current != expected {
                return Err(AppError::new(ErrorCode::HostKeyChanged, "The trusted host key changed during confirmation"));
            }
            tx.execute(
                "INSERT INTO trusted_host_keys VALUES (?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(host,port) DO UPDATE SET algorithm=excluded.algorithm,
                 public_key=excluded.public_key, fingerprint=excluded.fingerprint, trusted_at=excluded.trusted_at",
                params![endpoint.host, endpoint.port, new.algorithm, new.bytes, new.fingerprint, timestamp()?],
            )?;
            if stop.is_cancelled() {
                return Err(AppError::new(ErrorCode::Cancelled, "The connection was cancelled"));
            }
            tx.commit()?;
            Ok(())
        }).await
    }
}

fn find_host_key(conn: &Connection, endpoint: &Endpoint) -> AppResult<Option<HostKey>> {
    Ok(conn.query_row(
        "SELECT algorithm, public_key, fingerprint FROM trusted_host_keys WHERE host=?1 AND port=?2",
        params![endpoint.host, endpoint.port],
        |row| Ok(HostKey { algorithm: row.get(0)?, bytes: row.get(1)?, fingerprint: row.get(2)? }),
    ).optional()?)
}

fn migrate(conn: &mut Connection, path: &std::path::Path, version: u32) -> AppResult<()> {
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    if version > 0 {
        let backup = path.with_extension(format!("v{version}-{}.sqlite3", Uuid::new_v4()));
        conn.backup(rusqlite::MAIN_DB, &backup, None)?;
    }
    let tx = conn.transaction()?;
    if version == 0 {
        tx.execute_batch(include_str!("../migrations/001_initial.sql"))
            .map_err(|_| {
                AppError::new(
                    ErrorCode::Migration,
                    "The initial database migration failed",
                )
            })?;
        let defaults = AppSettings::default();
        tx.execute(
            "INSERT INTO settings (singleton_id,revision,close_to_tray,proxy_host,proxy_port,proxy_protocol,diagnostic_url) VALUES (1,?1,?2,?3,?4,?5,?6)",
            params![
                defaults.revision,
                defaults.close_to_tray,
                defaults.default_proxy.loopback_host,
                defaults.default_proxy.port,
                protocol_name(defaults.default_proxy.protocol),
                defaults.diagnostic_url
            ],
        )?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES (1,?1)",
            [timestamp()?],
        )?;
        tx.pragma_update(None, "user_version", 1)?;
    }
    if version < 2 {
        tx.execute_batch(include_str!("../migrations/002_host_keys.sql"))
            .map_err(|_| {
                AppError::new(
                    ErrorCode::Migration,
                    "The host key database migration failed",
                )
            })?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES (2,?1)",
            [timestamp()?],
        )?;
        tx.pragma_update(None, "user_version", 2)?;
    }
    if version < 3 {
        tx.execute_batch(include_str!("../migrations/003_no_proxy.sql"))
            .map_err(|_| {
                AppError::new(
                    ErrorCode::Migration,
                    "The no_proxy settings migration failed",
                )
            })?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES (3,?1)",
            [timestamp()?],
        )?;
        tx.pragma_update(None, "user_version", 3)?;
    }
    if version < 4 {
        tx.execute_batch(include_str!("../migrations/004_auth_agent.sql"))
            .map_err(|_| {
                AppError::new(
                    ErrorCode::Migration,
                    "The ssh-agent auth migration failed",
                )
            })?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES (4,?1)",
            [timestamp()?],
        )?;
        tx.pragma_update(None, "user_version", 4)?;
    }
    if version < 5 {
        tx.execute_batch(include_str!("../migrations/005_jump_host.sql"))
            .map_err(|_| {
                AppError::new(
                    ErrorCode::Migration,
                    "The jump host database migration failed",
                )
            })?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES (5,?1)",
            [timestamp()?],
        )?;
        tx.pragma_update(None, "user_version", 5)?;
    }
    if version < 6 {
        tx.execute_batch(include_str!("../migrations/006_remote_env_and_key_setup.sql"))
            .map_err(|_| {
                AppError::new(
                    ErrorCode::Migration,
                    "The remote environment and SSH key setup migration failed",
                )
            })?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES (6,?1)",
            [timestamp()?],
        )?;
        tx.pragma_update(None, "user_version", 6)?;
    }
    tx.commit()?;
    Ok(())
}

fn timestamp() -> AppResult<String> {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|_| AppError::new(ErrorCode::Storage, "The current timestamp cannot be stored"))
}

fn queue_ready(tx: &Transaction<'_>, reference: Uuid, now: &str) -> AppResult<()> {
    tx.execute("INSERT INTO credential_cleanup_jobs (credential_ref,state,created_at) VALUES (?1,'Ready',?2) ON CONFLICT(credential_ref) DO UPDATE SET state='Ready',operation_id=NULL", params![reference.to_string(), now])?;
    Ok(())
}

fn increment_revision(current: Revision) -> AppResult<Revision> {
    current.checked_add(1).ok_or_else(|| {
        AppError::new(
            ErrorCode::RevisionConflict,
            "The configuration revision is exhausted",
        )
    })
}

fn get_server(conn: &Connection, id: ServerId) -> AppResult<ServerRecord> {
    conn.query_row(
        &format!("SELECT {SERVER_COLUMNS} FROM servers WHERE id=?1"),
        [id.to_string()],
        parse_server,
    )
    .optional()?
    .ok_or_else(|| AppError::new(ErrorCode::NotFound, "The server was not found"))
}

fn check_revision(conn: &Connection, id: ServerId, revision: Revision) -> AppResult<ServerRecord> {
    let record = get_server(conn, id)?;
    if record.view.revision != revision {
        return Err(AppError::conflict());
    }
    Ok(record)
}

fn parse_server(row: &Row<'_>) -> rusqlite::Result<ServerRecord> {
    let credential_ref = row
        .get::<_, Option<String>>(13)?
        .map(|s| decode_uuid(&s, 13))
        .transpose()?;
    let auth_method = match row.get::<_, String>(6)?.as_str() {
        "password" => AuthMethod::Password,
        "privateKey" => AuthMethod::PrivateKey,
        "agent" => AuthMethod::Agent,
        _ => return Err(invalid_column(6)),
    };
    Ok(ServerRecord {
        view: ServerView {
            id: parse_uuid(row, 0)?,
            revision: row.get(1)?,
            draft: ServerDraft {
                name: row.get(2)?,
                host: row.get(3)?,
                ssh_port: row.get(4)?,
                username: row.get(5)?,
                auth_method,
                key_path: row.get::<_, Option<String>>(7)?.map(PathBuf::from),
                jump_host: parse_jump_host(row, 16)?,
                proxy: parse_proxy(row, 8)?,
                remote_port: row.get(11)?,
                auto_reconnect: row.get(12)?,
                sync_remote_env: row.get(21)?,
                auto_setup_ssh_key: row.get(22)?,
            },
            has_saved_credential: credential_ref.is_some(),
            created_at: row.get(14)?,
            updated_at: row.get(15)?,
        },
        credential_ref,
    })
}

fn parse_jump_host(row: &Row<'_>, start: usize) -> rusqlite::Result<Option<JumpHostConfig>> {
    let host: Option<String> = row.get(start)?;
    let port: Option<u16> = row.get(start + 1)?;
    let username: Option<String> = row.get(start + 2)?;
    let auth_method: Option<String> = row.get(start + 3)?;
    let key_path: Option<String> = row.get(start + 4)?;
    match (host, port, username, auth_method) {
        (None, None, None, None) if key_path.is_none() => Ok(None),
        (Some(host), Some(ssh_port), Some(username), Some(auth)) => {
            let auth_method = match auth.as_str() {
                "privateKey" => AuthMethod::PrivateKey,
                "agent" => AuthMethod::Agent,
                _ => return Err(invalid_column(start + 3)),
            };
            Ok(Some(JumpHostConfig {
                host,
                ssh_port,
                username,
                auth_method,
                key_path: key_path.map(PathBuf::from),
            }))
        }
        _ => Err(invalid_column(start)),
    }
}

fn parse_proxy(row: &Row<'_>, start: usize) -> rusqlite::Result<ProxyConfig> {
    let protocol = match row.get::<_, String>(start + 2)?.as_str() {
        "http" => ProxyProtocol::Http,
        "socks5" => ProxyProtocol::Socks5,
        _ => return Err(invalid_column(start + 2)),
    };
    Ok(ProxyConfig {
        loopback_host: row.get(start)?,
        port: row.get(start + 1)?,
        protocol,
    })
}

fn parse_uuid(row: &Row<'_>, column: usize) -> rusqlite::Result<Uuid> {
    decode_uuid(&row.get::<_, String>(column)?, column)
}

fn decode_uuid(text: &str, column: usize) -> rusqlite::Result<Uuid> {
    Uuid::parse_str(text).map_err(|_| invalid_column(column))
}

fn invalid_column(column: usize) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        rusqlite::types::Type::Text,
        "Invalid stored value".into(),
    )
}

fn protocol_name(protocol: ProxyProtocol) -> &'static str {
    match protocol {
        ProxyProtocol::Http => "http",
        ProxyProtocol::Socks5 => "socks5",
    }
}

fn auth_name(method: AuthMethod) -> &'static str {
    match method {
        AuthMethod::Password => "password",
        AuthMethod::PrivateKey => "privateKey",
        AuthMethod::Agent => "agent",
    }
}
