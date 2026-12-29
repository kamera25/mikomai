-- Migration 0005: Graph edge metadata (confidence, direction, provenance) and soft invalidation.

ALTER TABLE graph_edges ADD COLUMN data_json TEXT;
ALTER TABLE graph_edges ADD COLUMN valid INTEGER NOT NULL DEFAULT 1;

CREATE INDEX IF NOT EXISTS idx_graph_edges_valid_kind_from
    ON graph_edges(valid, kind, from_id);
CREATE INDEX IF NOT EXISTS idx_graph_edges_valid_kind_to
    ON graph_edges(valid, kind, to_id);
