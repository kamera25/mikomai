-- Migration 0009: Replace generic `app_documents` blob table with dedicated
-- singleton tables for `settings`, `scheduled_tasks`, and `operation_claims`.

CREATE TABLE IF NOT EXISTS settings (
    id              INTEGER PRIMARY KEY CHECK (id = 1),
    schema_version  INTEGER NOT NULL DEFAULT 1,
    payload         TEXT NOT NULL,
    updated_at      TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS scheduled_tasks (
    id              INTEGER PRIMARY KEY CHECK (id = 1),
    schema_version  INTEGER NOT NULL DEFAULT 1,
    payload         TEXT NOT NULL,
    updated_at      TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS operation_claims (
    id              INTEGER PRIMARY KEY CHECK (id = 1),
    schema_version  INTEGER NOT NULL DEFAULT 1,
    payload         TEXT NOT NULL,
    updated_at      TEXT NOT NULL
) STRICT;

INSERT OR REPLACE INTO settings (id, schema_version, payload, updated_at)
SELECT 1, schema_version, payload, updated_at FROM app_documents WHERE collection = 'settings';

INSERT OR REPLACE INTO scheduled_tasks (id, schema_version, payload, updated_at)
SELECT 1, schema_version, payload, updated_at FROM app_documents WHERE collection = 'scheduled_tasks';

INSERT OR REPLACE INTO operation_claims (id, schema_version, payload, updated_at)
SELECT 1, schema_version, payload, updated_at FROM app_documents WHERE collection = 'claims';

DROP TABLE IF EXISTS app_documents;
