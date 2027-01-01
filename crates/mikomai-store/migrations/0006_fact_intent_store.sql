-- Migration 0006: DB-driven (ARTEX-based) fact/intent graph store.
-- Supports runs, append-only canonical snapshots (with explicit observed_empty),
-- tiered deterministic facts, strict DAG fact_refs for stale propagation,
-- lane-routed intent queue, episodic cards, and FTS5 card search.

CREATE TABLE IF NOT EXISTS runs (
    run_id      TEXT PRIMARY KEY,
    session_id  TEXT NOT NULL,
    user_prompt TEXT NOT NULL,
    status      TEXT NOT NULL CHECK (status IN ('running', 'waiting_choice', 'waiting_approval', 'completed', 'failed', 'cancelled')),
    step_count  INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS idx_runs_session_created
    ON runs(session_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_runs_status
    ON runs(status);

CREATE TABLE IF NOT EXISTS canonical_snapshots (
    snapshot_id  TEXT PRIMARY KEY,
    device_id    TEXT,
    source_kind  TEXT NOT NULL,
    status       TEXT NOT NULL CHECK (status IN ('observed_data', 'observed_empty', 'error')),
    content_hash TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    raw_command  TEXT,
    observed_at  TEXT NOT NULL,
    seen_count   INTEGER NOT NULL DEFAULT 1,
    last_seen_at TEXT NOT NULL,
    ttl_sec      INTEGER NOT NULL,
    valid        INTEGER NOT NULL DEFAULT 1 CHECK (valid IN (0, 1))
) STRICT;
CREATE INDEX IF NOT EXISTS idx_canonical_snapshots_lookup
    ON canonical_snapshots(device_id, source_kind, valid, last_seen_at DESC);
CREATE INDEX IF NOT EXISTS idx_canonical_snapshots_valid_kind
    ON canonical_snapshots(valid, source_kind);

CREATE TABLE IF NOT EXISTS facts (
    fact_id            TEXT PRIMARY KEY,
    tier               INTEGER NOT NULL CHECK (tier IN (1, 2)),
    provenance         TEXT NOT NULL CHECK (provenance IN ('deterministic', 'user_input')),
    fact_type          TEXT NOT NULL,
    subject_id         TEXT NOT NULL,
    dedup_key          TEXT NOT NULL,
    title              TEXT NOT NULL,
    body_json          TEXT NOT NULL,
    anomaly_flags_json TEXT NOT NULL DEFAULT '[]',
    seen_count         INTEGER NOT NULL DEFAULT 1,
    first_seen_at      TEXT NOT NULL,
    last_seen_at       TEXT NOT NULL,
    valid              INTEGER NOT NULL DEFAULT 1 CHECK (valid IN (0, 1)),
    stale              INTEGER NOT NULL DEFAULT 0 CHECK (stale IN (0, 1))
) STRICT;
CREATE INDEX IF NOT EXISTS idx_facts_dedup
    ON facts(fact_type, subject_id, dedup_key, valid);
CREATE INDEX IF NOT EXISTS idx_facts_subject_live
    ON facts(subject_id, valid, stale);
CREATE INDEX IF NOT EXISTS idx_facts_live_recent
    ON facts(valid, stale, last_seen_at DESC);

CREATE TABLE IF NOT EXISTS fact_refs (
    parent_fact_id TEXT NOT NULL REFERENCES facts(fact_id) ON DELETE CASCADE,
    ref_kind       TEXT NOT NULL CHECK (ref_kind IN ('canonical', 'fact')),
    ref_id         TEXT NOT NULL,
    ref_hash       TEXT NOT NULL,
    PRIMARY KEY (parent_fact_id, ref_kind, ref_id)
) STRICT;
CREATE INDEX IF NOT EXISTS idx_fact_refs_reverse
    ON fact_refs(ref_kind, ref_id);

CREATE TABLE IF NOT EXISTS fact_supersedes (
    new_fact_id TEXT NOT NULL REFERENCES facts(fact_id) ON DELETE CASCADE,
    old_fact_id TEXT NOT NULL REFERENCES facts(fact_id) ON DELETE CASCADE,
    created_at  TEXT NOT NULL,
    PRIMARY KEY (new_fact_id, old_fact_id)
) STRICT;
CREATE INDEX IF NOT EXISTS idx_fact_supersedes_old
    ON fact_supersedes(old_fact_id);

CREATE TABLE IF NOT EXISTS intents (
    intent_id            TEXT PRIMARY KEY,
    run_id               TEXT NOT NULL REFERENCES runs(run_id) ON DELETE CASCADE,
    lane                 TEXT NOT NULL CHECK (lane IN ('local_db', 'stateless_io', 'session_io', 'write_gate')),
    tool_kind            TEXT NOT NULL,
    device_id            TEXT,
    params_json          TEXT NOT NULL,
    status               TEXT NOT NULL CHECK (status IN ('queued', 'running', 'succeeded', 'failed', 'blocked_approval', 'cancelled')),
    result_fact_ids_json TEXT NOT NULL DEFAULT '[]',
    error_summary        TEXT,
    created_at           TEXT NOT NULL,
    finished_at          TEXT
) STRICT;
CREATE INDEX IF NOT EXISTS idx_intents_run_status_created
    ON intents(run_id, status, created_at ASC);
CREATE INDEX IF NOT EXISTS idx_intents_lane_status
    ON intents(lane, status);

CREATE TABLE IF NOT EXISTS episodic_cards (
    card_id               TEXT PRIMARY KEY,
    run_id                TEXT NOT NULL REFERENCES runs(run_id) ON DELETE CASCADE,
    subject_entities_json TEXT NOT NULL,
    title                 TEXT NOT NULL,
    summary               TEXT NOT NULL,
    created_at            TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS idx_episodic_cards_run
    ON episodic_cards(run_id);
CREATE INDEX IF NOT EXISTS idx_episodic_cards_created
    ON episodic_cards(created_at DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS cards_fts USING fts5(
    card_id UNINDEXED,
    card_kind UNINDEXED,
    subject_id,
    title,
    keywords,
    tokenize = 'unicode61 remove_diacritics 2'
);
