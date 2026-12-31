use super::{active_runtime_for, STORE_DOC_KEY};
use crate::error::{AppError, AppResult};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum WatchMutation {
    Create {
        request: mikomai_core::watch::CreateWatchRequest,
    },
    Update {
        id: String,
        request: mikomai_core::watch::UpdateWatchRequest,
    },
    SetEnabled {
        id: String,
        enabled: bool,
    },
    Delete {
        id: String,
    },
    DeleteRun {
        id: String,
        run_id: String,
    },
    ClearUnread {
        id: String,
    },
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WatchChangeRecord {
    pub id: String,
    pub definition: Option<mikomai_core::watch::WatchDefinition>,
}
impl WatchMutation {
    pub(crate) fn validate(&self) -> Result<(), crate::error::AppError> {
        use crate::error::{AppError, ErrorCode};
        let invalid = |e| AppError::new(ErrorCode::InvalidInput, false, e);
        let (id, request) = match self {
            Self::Create { request } => (None, Some((&request.name, &request.ir))),
            Self::Update { id, request } => (Some(id), Some((&request.name, &request.ir))),
            Self::SetEnabled { id, .. } | Self::Delete { id } | Self::ClearUnread { id } => {
                (Some(id), None)
            }
            Self::DeleteRun { id, run_id } => {
                uuid::Uuid::parse_str(run_id).map_err(|_| invalid("invalid run id".to_owned()))?;
                (Some(id), None)
            }
        };
        if let Some(id) = id {
            uuid::Uuid::parse_str(id).map_err(|_| invalid("invalid task id".to_owned()))?;
        }
        if let Some((name, ir)) = request {
            if name.trim().is_empty() {
                return Err(invalid("Task name is required".to_owned()));
            }
            ir.validate().map_err(|e| invalid(e.to_string()))?;
        }
        Ok(())
    }
    pub(crate) fn apply_for(
        self,
        app_service: &crate::MikomaiService,
    ) -> AppResult<WatchChangeRecord> {
        let service = active_runtime_for(app_service)?.service.clone();
        let definition = match self {
            Self::Create { request } => service.create(request)?,
            Self::Update { id, request } => service.update(
                uuid::Uuid::parse_str(&id).map_err(|e| AppError::internal(e.to_string()))?,
                request,
            )?,
            Self::SetEnabled { id, enabled } => {
                let id =
                    uuid::Uuid::parse_str(&id).map_err(|e| AppError::internal(e.to_string()))?;
                if enabled {
                    service.enable(id)?
                } else {
                    service.disable(id)?
                }
            }
            Self::Delete { id } => {
                let parsed =
                    uuid::Uuid::parse_str(&id).map_err(|e| AppError::internal(e.to_string()))?;
                service.delete(parsed)?;
                crate::audit::clear_registered_watch_for(app_service, &parsed.to_string())?;
                return Ok(WatchChangeRecord {
                    id: parsed.to_string(),
                    definition: None,
                });
            }
            Self::DeleteRun { id, run_id } => {
                let parsed_id =
                    uuid::Uuid::parse_str(&id).map_err(|e| AppError::internal(e.to_string()))?;
                let parsed_run = uuid::Uuid::parse_str(&run_id)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                service.delete_run(parsed_id, parsed_run)?
            }
            Self::ClearUnread { id } => {
                let parsed_id =
                    uuid::Uuid::parse_str(&id).map_err(|e| AppError::internal(e.to_string()))?;
                service.clear_unread(parsed_id)?
            }
        };
        Ok(WatchChangeRecord {
            id: definition.id.to_string(),
            definition: Some(definition),
        })
    }
}
pub(crate) fn load_definitions(
    service: &crate::MikomaiService,
) -> Result<Vec<mikomai_core::watch::WatchDefinition>, crate::error::AppError> {
    let value = service
        .load_document(STORE_DOC_KEY)
        .map_err(crate::error::AppError::storage)?
        .unwrap_or(serde_json::json!([]));
    let watches: Vec<mikomai_core::watch::WatchDefinition> = serde_json::from_value(value)
        .map_err(|e| crate::error::AppError::storage(e.to_string()))?;
    for watch in &watches {
        watch
            .ir
            .validate()
            .map_err(crate::error::AppError::storage)?;
    }
    Ok(watches)
}
