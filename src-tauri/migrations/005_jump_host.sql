ALTER TABLE servers ADD COLUMN jump_host TEXT;
ALTER TABLE servers ADD COLUMN jump_port INTEGER;
ALTER TABLE servers ADD COLUMN jump_username TEXT;
ALTER TABLE servers ADD COLUMN jump_auth_method TEXT CHECK (jump_auth_method IS NULL OR jump_auth_method IN ('privateKey', 'agent'));
ALTER TABLE servers ADD COLUMN jump_key_path TEXT;
