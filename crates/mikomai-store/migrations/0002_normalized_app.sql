-- Migration v2: normalized tables for core application entities alongside
-- existing `app_documents` for backwards-compatible structured snapshots.

CREATE TABLE IF NOT EXISTS connections (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    host            TEXT NOT NULL,
    port            TEXT NOT NULL,
    connection_type TEXT,
    device_type     TEXT NOT NULL,
    username        TEXT NOT NULL DEFAULT '',
    has_password    INTEGER NOT NULL DEFAULT 0,
    has_enable      INTEGER NOT NULL DEFAULT 0,
    snmp_json       TEXT,
    updated_at      TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS sessions (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    is_active   INTEGER NOT NULL DEFAULT 0,
    updated_at  TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS messages (
    id              TEXT PRIMARY KEY,
    session_id      TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    seq             INTEGER NOT NULL,
    role            TEXT NOT NULL,
    text            TEXT NOT NULL,
    metadata_json   TEXT,
    created_at      TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS idx_messages_session_seq ON messages(session_id, seq ASC);

CREATE TABLE IF NOT EXISTS tasks (
    id          TEXT PRIMARY KEY,
    state       TEXT NOT NULL,
    kind        TEXT NOT NULL,
    result      TEXT NOT NULL DEFAULT '',
    updated_at  TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS task_events (
    task_id         TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    seq             INTEGER NOT NULL,
    kind            TEXT NOT NULL,
    payload_json    TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    PRIMARY KEY (task_id, seq)
) STRICT;

CREATE TABLE IF NOT EXISTS operations (
    id              TEXT PRIMARY KEY,
    tool_id         TEXT NOT NULL,
    target          TEXT,
    plan_hash       TEXT NOT NULL,
    status          TEXT NOT NULL,
    expires_at      TEXT,
    pre_snapshot_id TEXT,
    plan_json       TEXT NOT NULL,
    updated_at      TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS approvals (
    operation_id    TEXT PRIMARY KEY REFERENCES operations(id) ON DELETE CASCADE,
    plan_hash       TEXT NOT NULL,
    status          TEXT NOT NULL,
    updated_at      TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS audit_logs (
    id              TEXT PRIMARY KEY,
    task_id         TEXT,
    event_type      TEXT NOT NULL,
    integrity_hash  TEXT NOT NULL,
    payload_json    TEXT NOT NULL,
    created_at      TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS idx_audit_logs_task ON audit_logs(task_id, created_at DESC);
