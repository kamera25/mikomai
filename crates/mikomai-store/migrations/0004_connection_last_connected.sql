-- Migration v4: track last successful connection timestamp on connections.
ALTER TABLE connections ADD COLUMN last_connected_at TEXT;
