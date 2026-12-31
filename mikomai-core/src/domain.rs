//! Domain models and deterministic policies.
pub mod desired;
pub mod evidence;
pub mod fact_intent;
pub mod harness;
pub mod index_card;
pub mod observation;
pub mod observation_analytics;
pub mod operation;
pub mod planner_action;
pub mod task;
pub use evidence::{Evidence, ObservationSource, Provenance, ProvenanceOrigin};
pub use fact_intent::{
    CanonicalSnapshotRecord, CardSearchHit, EpisodicCardRecord, FactDetailRecord, FactIntentPort,
    FactProvenanceKind, FactRecord, FactRefKindSpec, FactRefRecord, FactTierKind, FactUpsertResult,
    IntentRecord, IntentStatusKind, NewFactRecord, ObservationState, RunRecord, RunStatusKind,
    SnapshotStatusKind,
};
pub use harness::{HarnessState, HarnessStateMachine};
pub use index_card::{
    format_age_label, format_live_fact_title, format_past_context_title, CardKind, IndexCard,
};
pub use observation::{ActionType, Decision, Observation};
pub use observation_analytics::{
    ArpNdpDualStackSummary, DefaultRouteInfo, DualStackMacEntry, ObservationAnalyticsPort,
    ObservationAnalyticsReport, TableAggregate,
};
pub use operation::{ChangePlanner, OperationClass, OperationGate, OperationPlan, OperationStatus};
pub use planner_action::{
    validate_supporting_facts, ChoiceSpec, IntentLaneSpec, IntentSpec, OperationPlanSpec,
    PlannerAction, MAX_DISPATCH_INTENTS,
};
pub use task::{Task, TaskSnapshot, TaskStatus};
