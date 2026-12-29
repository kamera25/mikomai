//! Vendor-specific deterministic parsers for router canonicalization.
use crate::error::AdapterResult;
use serde_json::Value;

mod yamaha;

pub(super) struct VendorParsed {
    pub(super) normalized: Value,
    pub(super) mode: &'static str,
}

/// Dispatches vendor-specific deterministic parsers before falling back to
/// schema-driven LLM candidate selection.
pub(super) fn try_parse(
    table: &str,
    device: &str,
    os_type: &str,
    raw: &str,
) -> AdapterResult<Option<VendorParsed>> {
    if let Some(parsed) = yamaha::try_parse(table, device, os_type, raw)? {
        return Ok(Some(parsed));
    }
    Ok(None)
}
