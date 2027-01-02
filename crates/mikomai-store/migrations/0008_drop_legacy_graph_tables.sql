-- Migration 0008: Drop legacy SQLite graph/observation tables.
-- All observations now live in `canonical_snapshots` (L0) and all projected
-- devices/entities/edges live in `facts` (internal `fact_type` prefix '__graph:').

DROP TABLE IF EXISTS graph_edges;
DROP TABLE IF EXISTS graph_entities;
DROP TABLE IF EXISTS observations;
DROP TABLE IF EXISTS devices;
