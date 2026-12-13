ALTER TABLE settings ADD COLUMN no_proxy TEXT NOT NULL DEFAULT 'localhost,127.0.0.1,::1';
