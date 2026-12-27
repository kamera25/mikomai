-- Migration v3: add remaining typed columns so connections, sessions, and tasks
-- live exclusively in normalized tables with zero double writes to app_documents.

ALTER TABLE connections ADD COLUMN source_id TEXT;
ALTER TABLE connections ADD COLUMN snmp_prompted INTEGER NOT NULL DEFAULT 0;

ALTER TABLE sessions ADD COLUMN updated_at_epoch REAL NOT NULL DEFAULT 0;

ALTER TABLE tasks ADD COLUMN bucket TEXT NOT NULL DEFAULT '';
ALTER TABLE tasks ADD COLUMN raw_id TEXT NOT NULL DEFAULT '';
ALTER TABLE tasks ADD COLUMN record_json TEXT;
