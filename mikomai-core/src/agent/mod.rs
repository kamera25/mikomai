//! Application policy for agent planning and grounded answer generation.
//! Model execution and native approval transport are supplied through ports.
pub mod inventory;
pub mod planner;
#[cfg(test)]
mod tests;

pub(crate) use inventory::{observed_request, ping_statistics_target};
pub use inventory::{
    rag_brand_for_device_type, registered_arp_decision, registered_manual_query, RegisteredDevice,
};
pub use planner::AgentPlanner;
