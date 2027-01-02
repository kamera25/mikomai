// Command enum, event listener callback interface, and `MikomaiService` object.
#[derive(uniffi::Enum)]
pub enum Command {
    StartWatch,
    StopWatch,
    RunWatch {
        watch_id: String,
    },
    MutateWatch {
        mutation: WatchMutation,
    },
    UpdateCredentials {
        update: CredentialUpdate,
    },
    UpdateSnmpCredentials {
        update: SnmpCredentialUpdate,
    },
    CreateOperationPlan {
        connection_id: String,
        proposal: String,
        rationale: String,
    },
    ApproveOperation {
        plan_id: String,
        plan_hash: String,
    },
    RejectOperation {
        plan_id: String,
        plan_hash: String,
    },
    DeleteAgentTask {
        task_id: String,
    },
    DeleteAllAgentTasks,
    PruneFactIntent {
        retention_sec: i64,
        keep_snapshots_per_key: u32,
    },
    InstallMib {
        path: String,
        vendor: String,
    },
    DeleteMib {
        name: String,
    },
    RerunAgentTaskDeterministic {
        task_id: String,
    },
    RegisterTaskFromAgentHistory {
        task_id: String,
        schedule_text: String,
    },
    ConfigureModel {
        configuration: ModelConfiguration,
    },
    SaveSettings {
        settings: SettingsRecord,
    },
    SaveSessions {
        state: SessionStateRecord,
    },
    SaveConnections {
        connections: Vec<ConnectionRecord>,
    },
    Chat {
        request: ChatRequest,
    },
    ResumeTask {
        request: ChatRequest,
        task_id: String,
        saved: bool,
    },
    ReadDevice {
        target: String,
        commands: Vec<String>,
        timeout_seconds: u32,
    },
    TestConnection {
        request: ConnectionTestRequest,
    },
    ExecuteApproved {
        plan_id: String,
        plan_hash: String,
    },
    Contract {
        fixture_json: String,
    },
}

#[uniffi::export(callback_interface)]
pub trait EventListener: Send + Sync {
    fn on_event(&self, event: TaskEvent);
}
struct Sink(Arc<dyn EventListener>);
impl mikomai_app::api::EventListener for Sink {
    fn on_event(&self, event: mikomai_app::api::TaskEvent) {
        self.0.on_event(event.into());
    }
}
#[derive(uniffi::Object)]
pub struct MikomaiService {
    engine: Arc<mikomai_app::api::Engine>,
}
#[uniffi::export]
impl MikomaiService {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        let llama = Arc::new(mikomai_llm_llamacpp::LocalInference::default());
        let embedder = Arc::new(mikomai_llm_llamacpp::EmbeddingGemma2Gguf::new());
        let service = Arc::new(wire_default_adapters(
            mikomai_app::MikomaiService::default()
                .with_local_backend(llama)
                .with_embedder(embedder),
        ));
        Arc::new(Self {
            engine: Arc::new(mikomai_app::api::Engine::new(service)),
        })
    }
    pub fn submit(&self, command: Command) -> Result<String, AppError> {
        use mikomai_app::api::Command as C;
        let command = match command {
            Command::StartWatch => C::StartWatch,
            Command::StopWatch => C::StopWatch,
            Command::RunWatch { watch_id } => C::RunWatch { watch_id },
            Command::MutateWatch { mutation } => C::MutateWatch {
                mutation: mutation.try_into()?,
            },
            Command::UpdateCredentials { update } => C::UpdateCredentials {
                update: update.into(),
            },
            Command::UpdateSnmpCredentials { update } => C::UpdateSnmpCredentials {
                update: update.into(),
            },
            Command::CreateOperationPlan {
                connection_id,
                proposal,
                rationale,
            } => C::CreateOperationPlan {
                connection_id,
                proposal,
                rationale,
            },
            Command::ApproveOperation { plan_id, plan_hash } => {
                C::ApproveOperation { plan_id, plan_hash }
            }
            Command::RejectOperation { plan_id, plan_hash } => {
                C::RejectOperation { plan_id, plan_hash }
            }
            Command::DeleteAgentTask { task_id } => C::DeleteAgentTask { task_id },
            Command::DeleteAllAgentTasks => C::DeleteAllAgentTasks,
            Command::PruneFactIntent {
                retention_sec,
                keep_snapshots_per_key,
            } => C::PruneFactIntent {
                retention_sec,
                keep_snapshots_per_key,
            },
            Command::InstallMib { path, vendor } => C::InstallMib { path, vendor },
            Command::DeleteMib { name } => C::DeleteMib { name },
            Command::RerunAgentTaskDeterministic { task_id } => {
                C::RerunAgentTaskDeterministic { task_id }
            }
            Command::RegisterTaskFromAgentHistory {
                task_id,
                schedule_text,
            } => C::RegisterTaskFromAgentHistory {
                task_id,
                schedule_text,
            },
            Command::ConfigureModel { configuration } => C::ConfigureModel {
                configuration: configuration.into(),
            },
            Command::SaveSettings { settings } => C::SaveSettings {
                settings: settings.into(),
            },
            Command::SaveSessions { state } => C::SaveSessions {
                state: state.into(),
            },
            Command::SaveConnections { connections } => C::SaveConnections {
                connections: connections.into_iter().map(Into::into).collect(),
            },
            Command::Chat { request } => C::Chat {
                request: request.into(),
            },
            Command::ResumeTask {
                request,
                task_id,
                saved,
            } => C::ResumeTask {
                request: request.into(),
                task_id,
                saved,
            },
            Command::ReadDevice {
                target,
                commands,
                timeout_seconds,
            } => C::ReadDevice {
                target,
                commands,
                timeout_seconds,
            },
            Command::TestConnection { request } => C::TestConnection {
                request: request.into(),
            },
            Command::ExecuteApproved { plan_id, plan_hash } => {
                C::ExecuteApproved { plan_id, plan_hash }
            }
            Command::Contract { fixture_json } => C::Contract { fixture_json },
        };
        self.engine.submit(command).map_err(AppError::from)
    }
    pub fn query(&self, query: Query) -> Result<QueryResponse, AppError> {
        self.engine
            .query_request(query.into())
            .map(Into::into)
            .map_err(AppError::from)
    }
    pub fn cancel(&self, task_id: String) -> Result<(), AppError> {
        self.engine.cancel(&task_id).map_err(AppError::from)
    }
    pub fn resume(&self, task_id: String) -> Result<(), AppError> {
        self.engine.resume(&task_id).map_err(AppError::from)
    }
    pub fn subscribe(&self, listener: Box<dyn EventListener>) {
        self.engine.subscribe(Arc::new(Sink(Arc::from(listener))));
    }
}

impl Drop for MikomaiService {
    fn drop(&mut self) {
        self.engine.shutdown();
    }
}
