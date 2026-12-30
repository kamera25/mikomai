-- Mikomai SQLite WAL Schema v1 (normalized, broker-free, multi-process safe)

CREATE TABLE IF NOT EXISTS schema_migrations (
    version     INTEGER PRIMARY KEY,
    applied_at  TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS app_documents (
    collection      TEXT PRIMARY KEY,
    schema_version  INTEGER NOT NULL DEFAULT 1,
    payload         TEXT NOT NULL,
    updated_at      TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS devices (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    observation_id  TEXT,
    observed_at     TEXT,
    data_json       TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS idx_devices_name ON devices(name);

CREATE TABLE IF NOT EXISTS observations (
    id                  TEXT PRIMARY KEY,
    source_id           TEXT NOT NULL,
    device_name         TEXT NOT NULL,
    kind                TEXT NOT NULL,
    collected_at        TEXT NOT NULL,
    raw                 TEXT NOT NULL,
    normalized_json     TEXT,
    canonical_json      TEXT,
    evidence_json       TEXT,
    normalizer_version  TEXT NOT NULL,
    schema_version      INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE INDEX IF NOT EXISTS idx_observations_lookup
    ON observations(device_name, kind, collected_at DESC, id ASC);
CREATE INDEX IF NOT EXISTS idx_observations_kind_time
    ON observations(kind, collected_at DESC);

CREATE TABLE IF NOT EXISTS graph_entities (
    entity_table    TEXT NOT NULL,
    id              TEXT NOT NULL,
    entity_key      TEXT NOT NULL,
    device_name     TEXT,
    address         TEXT,
    name            TEXT,
    data_json       TEXT NOT NULL,
    observation_id  TEXT,
    observed_at     TEXT,
    schema_version  INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (entity_table, id)
) STRICT;
CREATE INDEX IF NOT EXISTS idx_graph_entities_table_device
    ON graph_entities(entity_table, device_name);
CREATE INDEX IF NOT EXISTS idx_graph_entities_table_key
    ON graph_entities(entity_table, entity_key);
CREATE INDEX IF NOT EXISTS idx_graph_entities_id
    ON graph_entities(id);

CREATE TABLE IF NOT EXISTS graph_edges (
    edge_key        TEXT PRIMARY KEY,
    id              TEXT NOT NULL,
    kind            TEXT NOT NULL,
    from_id         TEXT NOT NULL,
    to_id           TEXT NOT NULL,
    observation_id  TEXT,
    updated_at      TEXT NOT NULL,
    schema_version  INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE INDEX IF NOT EXISTS idx_graph_edges_kind_from ON graph_edges(kind, from_id);
CREATE INDEX IF NOT EXISTS idx_graph_edges_kind_to   ON graph_edges(kind, to_id);

CREATE TABLE IF NOT EXISTS rag_chunks (
    id              TEXT PRIMARY KEY,
    path            TEXT NOT NULL,
    chunk_index     INTEGER NOT NULL,
    brand           TEXT NOT NULL DEFAULT '',
    title           TEXT NOT NULL DEFAULT '',
    summary         TEXT NOT NULL DEFAULT '',
    os_version      TEXT NOT NULL DEFAULT '',
    category        TEXT NOT NULL DEFAULT '',
    command_type    TEXT NOT NULL DEFAULT '',
    target_model    TEXT NOT NULL DEFAULT '',
    content_hash    TEXT NOT NULL DEFAULT '',
    text            TEXT NOT NULL,
    embedding_blob  BLOB,
    embedding_dim   INTEGER NOT NULL DEFAULT 0,
    schema_version  INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE INDEX IF NOT EXISTS idx_rag_chunks_path  ON rag_chunks(path);
CREATE INDEX IF NOT EXISTS idx_rag_chunks_brand ON rag_chunks(brand);

CREATE VIRTUAL TABLE IF NOT EXISTS rag_chunks_fts USING fts5(
    chunk_id UNINDEXED,
    path,
    brand,
    title,
    text,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE IF NOT EXISTS mib_modules (
    name            TEXT PRIMARY KEY,
    vendor          TEXT NOT NULL,
    source          TEXT NOT NULL,
    license         TEXT NOT NULL,
    object_count    INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE TABLE IF NOT EXISTS mib_objects (
    module          TEXT NOT NULL,
    symbol          TEXT NOT NULL,
    oid             TEXT NOT NULL,
    syntax          TEXT NOT NULL DEFAULT '',
    access          TEXT NOT NULL DEFAULT 'read-only',
    description     TEXT NOT NULL DEFAULT '',
    vendor          TEXT NOT NULL DEFAULT 'standard',
    PRIMARY KEY (module, symbol)
) STRICT;
CREATE INDEX IF NOT EXISTS idx_mib_objects_oid    ON mib_objects(oid);
CREATE INDEX IF NOT EXISTS idx_mib_objects_symbol ON mib_objects(symbol);
CREATE INDEX IF NOT EXISTS idx_mib_objects_module ON mib_objects(module);
