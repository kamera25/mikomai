//! DB-driven (ARTEX-based) persistence for runs, canonical snapshots,
//! tiered deterministic facts, strict DAG `fact_refs`, lane-routed intents,
//! episodic cards, and FTS5 card search.

mod cards;
mod facts;
mod intents;
mod prune;
mod runs;
mod snapshots;
#[cfg(test)]
mod tests;
mod types;

pub use prune::{
    DEFAULT_KEEP_FACTS_PER_KEY, DEFAULT_KEEP_SNAPSHOTS_PER_KEY, DEFAULT_PRUNE_RETENTION_SEC,
};
pub use types::*;
