//! DB-driven (ARTEX-based) persistence for runs, canonical snapshots,
//! tiered deterministic facts, strict DAG `fact_refs`, lane-routed intents,
//! episodic cards, and FTS5 card search.

mod cards;
mod facts;
mod intents;
mod runs;
mod snapshots;
#[cfg(test)]
mod tests;
mod types;

pub use types::*;
