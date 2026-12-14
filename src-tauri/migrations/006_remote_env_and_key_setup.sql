ALTER TABLE servers ADD COLUMN sync_remote_env INTEGER NOT NULL DEFAULT 0 CHECK (sync_remote_env IN (0, 1));
ALTER TABLE servers ADD COLUMN auto_setup_ssh_key INTEGER NOT NULL DEFAULT 0 CHECK (auto_setup_ssh_key IN (0, 1));
