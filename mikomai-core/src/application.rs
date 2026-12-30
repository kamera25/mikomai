//! Application services orchestrate domain policy through outbound ports.
use crate::dispatch::{select_dispatch_mode, DispatchMode};
use crate::domain::{
    Evidence, HarnessState, HarnessStateMachine, OperationGate, OperationPlan, OperationStatus,
    TaskSnapshot, TaskStatus,
};
use crate::error::{CoreError, CoreErrorKind, CoreResult};
use crate::port::{
    HistoryRepository, PlanDecision, PlannerPort, ReportEvent, ReporterPort, ToolExecutorPort,
    ToolResult,
};
use crate::TaskRepository;
use std::fmt;
use uuid::Uuid;

/// Typed outcome classification for chat responses, centralizing marker checks
/// in one place instead of duplicating string prefix heuristics across layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatOutcome {
    Completed,
    AwaitingUser,
    AwaitingApproval,
}

impl ChatOutcome {
    pub fn classify(response: &str) -> Self {
        if response.starts_with("### ❓") || response.starts_with("__ASK_HUMAN__") {
            Self::AwaitingUser
        } else if response.starts_with("### ✅ 承認待ち")
            || response.starts_with("### ✅")
            || response.starts_with("__MIKOMAI_APPROVAL_PLAN__")
        {
            Self::AwaitingApproval
        } else {
            Self::Completed
        }
    }

    pub fn to_task_status(self) -> TaskStatus {
        match self {
            Self::AwaitingUser => TaskStatus::AwaitingInput,
            Self::AwaitingApproval => TaskStatus::AwaitingApproval,
            Self::Completed => TaskStatus::Completed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationError {
    pub message: String,
}
impl ApplicationError {
    pub fn storage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}
impl fmt::Display for ApplicationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for ApplicationError {}
pub type ApplicationResult<T> = Result<T, ApplicationError>;

pub struct TaskManager<R> {
    repository: R,
}
impl<R: TaskRepository> TaskManager<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }
    pub fn start(&self, goal: impl Into<String>) -> ApplicationResult<TaskSnapshot> {
        let snapshot = TaskSnapshot::new(goal);
        self.repository.save(&snapshot)?;
        Ok(snapshot)
    }
    pub fn resume(&self, id: Uuid) -> ApplicationResult<Option<TaskSnapshot>> {
        self.repository.load(id)
    }
    pub fn update(&self, snapshot: &TaskSnapshot) -> ApplicationResult<()> {
        self.repository.save(snapshot)
    }

    /// Runs a chat service while keeping the task snapshot as the durable
    /// source of execution state for every entry point.
    pub async fn run_chat<'a, P, E, Reporter>(
        &self,
        service: &ChatService<'a, P, E, Reporter>,
        mut task: TaskSnapshot,
    ) -> CoreResult<String>
    where
        P: PlannerPort,
        E: ToolExecutorPort,
        Reporter: ReporterPort,
    {
        task.status = TaskStatus::Running;
        self.update(&task)
            .map_err(|e| CoreError::internal(e.to_string()))?;
        match service.answer(task.clone()).await {
            Ok(answer) => {
                task.status = ChatOutcome::classify(&answer).to_task_status();
                self.update(&task)
                    .map_err(|e| CoreError::internal(e.to_string()))?;
                Ok(answer)
            }
            Err(error) => {
                task.status = TaskStatus::Failed;
                self.update(&task)
                    .map_err(|e| CoreError::internal(e.to_string()))?;
                Err(error)
            }
        }
    }
}

pub struct ChatService<'a, P, E, R> {
    planner: &'a P,
    executor: &'a E,
    reporter: &'a R,
    max_steps: usize,
}
impl<'a, P: PlannerPort, E: ToolExecutorPort, R: ReporterPort> ChatService<'a, P, E, R> {
    pub fn new(planner: &'a P, executor: &'a E, reporter: &'a R) -> Self {
        Self {
            planner,
            executor,
            reporter,
            max_steps: 8,
        }
    }
    pub fn with_max_steps(mut self, max_steps: usize) -> Self {
        self.max_steps = max_steps;
        self
    }
    pub async fn answer(&self, mut task: TaskSnapshot) -> CoreResult<String> {
        let mode = match select_dispatch_mode(&task.task.goal) {
            // Successful fast routes finish before entering this service.
            DispatchMode::FastRouter => DispatchMode::Agent,
            mode => mode,
        };
        self.reporter.report(ReportEvent::Status {
            task_id: task.task.id,
            status: format!("dispatch:{}", dispatch_name(mode)),
        });
        task.status = TaskStatus::Running;
        self.reporter.report(ReportEvent::TaskStarted {
            task_id: task.task.id,
        });
        let mut machine = HarnessStateMachine::new(self.max_steps);
        machine.transition(HarnessState::Observing)?;
        loop {
            machine.transition(HarnessState::Deciding)?;
            self.reporter.report(ReportEvent::Status {
                task_id: task.task.id,
                status: serde_json::json!({"phase":"計画", "nextAction":"観測結果から次の操作を選択", "detail":"目的と収集済みの情報を確認しています"}).to_string(),
            });
            match self.planner.plan(&task).await? {
                PlanDecision::Complete { brief } => {
                    machine.transition(HarnessState::Finished)?;
                    task.status = TaskStatus::Completed;
                    self.reporter.report(ReportEvent::Completed {
                        task_id: task.task.id,
                        answer: brief.clone(),
                    });
                    return Ok(brief);
                }
                PlanDecision::AskUser { message } => {
                    machine.transition(HarnessState::AskingHuman)?;
                    task.status = TaskStatus::AwaitingInput;
                    return Ok(format!("### ❓ 確認要求\n{message}"));
                }
                PlanDecision::AwaitApproval { plan, message } => {
                    machine.transition(HarnessState::AskingHuman)?;
                    task.status = TaskStatus::AwaitingApproval;
                    self.reporter.report(ReportEvent::ApprovalRequired {
                        task_id: task.task.id,
                        plan,
                        message: message.clone(),
                    });
                    return Ok(format!("### ✅ 承認待ち\n{message}"));
                }
                PlanDecision::Fail { message } => {
                    machine.transition(HarnessState::Failed).ok();
                    task.status = TaskStatus::Failed;
                    return Err(CoreError::internal(message));
                }
                PlanDecision::Observe { tool, target, args } => {
                    if let Some(observation) =
                        crate::agent::observed_request(&task, &tool, target.as_deref(), &args, &[])
                    {
                        if observation.source.success != Some(false)
                            && !observation
                                .content
                                .starts_with("FastRouter execution failed:")
                        {
                            machine.transition(HarnessState::AskingHuman)?;
                            return Ok(format!("### ❓ 確認要求\n同じ操作の再実行を停止しました。取得済みの結果:\n{}\n依頼全体の完了は未確認です。追加で確認する対象・条件を指定してください。", observation.content));
                        }
                    }
                    machine.transition(HarnessState::Validating)?;
                    self.reporter.report(ReportEvent::Status {
                        task_id: task.task.id,
                        status: serde_json::json!({"phase":"実行", "nextAction":"実行結果を確認", "detail":format!("{} · {}", tool, target.as_deref().unwrap_or("ローカル"))}).to_string(),
                    });
                    let result = match self
                        .executor
                        .execute(task.task.id, &tool, target.as_deref(), &args)
                        .await
                    {
                        Ok(result) => result,
                        Err(error) if error.kind == CoreErrorKind::InvalidInput => {
                            machine.transition(HarnessState::Deciding)?;
                            machine.transition(HarnessState::AskingHuman)?;
                            task.status = TaskStatus::AwaitingInput;
                            return Ok(format!("### ❓ 確認要求\n{}", error.message));
                        }
                        Err(error) => return Err(error),
                    };
                    if !result.success {
                        return Err(CoreError::internal(read_only_tool_error(
                            &tool,
                            &result.output,
                        )));
                    }
                    let mut evidence =
                        Evidence::from_tool(result.output.clone(), target, Some(tool));
                    evidence.source.request = Some(args.to_string());
                    task.evidence.push(evidence.clone());
                    self.reporter.report(ReportEvent::Evidence {
                        task_id: task.task.id,
                        evidence,
                    });
                    machine.transition(HarnessState::Acting)?;
                    machine.transition(HarnessState::Evaluating)?;
                }
            }
        }
    }
}

fn read_only_tool_error(tool: &str, output: &str) -> String {
    let mut message = format!("read-only tool `{tool}` failed: {output}");
    let normalized = output.to_ascii_lowercase();
    if normalized.contains("authentication failed")
        || normalized.contains("authentication to device failed")
        || normalized.contains("auth_failed")
        || normalized.contains("netmikoauthenticationexception")
    {
        message.push_str("\n\n認証に失敗しました。設定情報のベンダー（機器種別）が接続先の実機と一致しているか確認してください。併せて、ユーザー名・パスワードやSSH鍵の設定も確認してください。");
    }
    message
}

fn dispatch_name(mode: DispatchMode) -> &'static str {
    match mode {
        DispatchMode::Worker => "worker",
        DispatchMode::FastRouter => "fast_router",
        DispatchMode::Agent => "agent",
    }
}

pub struct DiagnoseService<'a, P, E, R> {
    chat: ChatService<'a, P, E, R>,
}
impl<'a, P: PlannerPort, E: ToolExecutorPort, R: ReporterPort> DiagnoseService<'a, P, E, R> {
    pub fn new(planner: &'a P, executor: &'a E, reporter: &'a R) -> Self {
        Self {
            chat: ChatService::new(planner, executor, reporter),
        }
    }
    pub async fn diagnose(&self, task: TaskSnapshot) -> CoreResult<String> {
        self.chat.answer(task).await
    }
}

pub struct ChangeService<'a, E> {
    executor: &'a E,
}
impl<'a, E: ToolExecutorPort> ChangeService<'a, E> {
    pub fn new(executor: &'a E) -> Self {
        Self { executor }
    }
    pub fn create_plan(
        tool: impl Into<String>,
        target: Option<String>,
        args: serde_json::Value,
        rationale: impl Into<String>,
    ) -> crate::error::CoreResult<OperationPlan> {
        OperationPlan::new(tool, target, args, rationale)
    }
    pub fn approve_plan(plan: &mut OperationPlan, plan_hash: &str) -> crate::error::CoreResult<()> {
        OperationGate::approve(plan, plan_hash)
    }

    pub async fn execute(
        &self,
        task_id: Uuid,
        plan: &mut OperationPlan,
        approved_hash: &str,
    ) -> CoreResult<ToolResult> {
        OperationGate::authorize(plan, Some(approved_hash))?;
        plan.status = OperationStatus::Executing;
        let result = self
            .executor
            .execute(task_id, &plan.tool_id, plan.target.as_deref(), &plan.args)
            .await;
        plan.status = if result.as_ref().map(|value| value.success).unwrap_or(false) {
            OperationStatus::Executed
        } else {
            OperationStatus::Failed
        };
        result
    }

    pub async fn execute_and_record<H: HistoryRepository>(
        &self,
        task_id: Uuid,
        plan: &mut OperationPlan,
        approved_hash: &str,
        history: &H,
    ) -> CoreResult<ToolResult> {
        history
            .prepare(task_id)
            .map_err(|e| CoreError::internal(e.to_string()))?;
        let result = self.execute(task_id, plan, approved_hash).await?;
        let evidence = Evidence::from_tool(
            result.output.clone(),
            plan.target.clone(),
            Some(plan.tool_id.clone()),
        );
        history
            .append(task_id, &evidence)
            .map_err(|e| CoreError::internal(e.to_string()))?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port::{PlanDecision, PortFuture};
    use std::sync::{Arc, Mutex};

    #[test]
    fn execution_boundary_never_runs_the_same_successful_request_twice() {
        struct Repeating;
        impl PlannerPort for Repeating {
            fn plan<'a>(&'a self, _: &'a TaskSnapshot) -> PortFuture<'a, PlanDecision> {
                Box::pin(async {
                    Ok(PlanDecision::Observe {
                        tool: "show_state".into(),
                        target: Some("sw1".into()),
                        args: serde_json::json!({"resource":"interfaces"}),
                    })
                })
            }
        }
        let calls = Arc::new(Mutex::new(0));
        let answer = crate::block_on(
            ChatService::new(&Repeating, &FakeExecutor(calls.clone()), &Events::default())
                .answer(TaskSnapshot::new("状態とログを確認")),
        )
        .unwrap();
        assert_eq!(*calls.lock().unwrap(), 1);
        assert!(answer.contains("再実行を停止"));
        assert!(answer.contains("完了は未確認"));
    }

    struct ScriptedPlanner(Mutex<usize>);
    impl PlannerPort for ScriptedPlanner {
        fn plan<'a>(&'a self, _task: &'a TaskSnapshot) -> PortFuture<'a, PlanDecision> {
            Box::pin(async move {
                let mut step = self.0.lock().unwrap();
                let decision = if *step == 0 {
                    PlanDecision::Observe {
                        tool: "show_state".into(),
                        target: Some("sw1".into()),
                        args: serde_json::json!({"resource": "interfaces"}),
                    }
                } else {
                    PlanDecision::Complete {
                        brief: "診断完了".into(),
                    }
                };
                *step += 1;
                Ok(decision)
            })
        }
    }
    struct FakeExecutor(Arc<Mutex<usize>>);
    impl ToolExecutorPort for FakeExecutor {
        fn execute<'a>(
            &'a self,
            _task_id: Uuid,
            _tool: &'a str,
            _target: Option<&'a str>,
            _args: &'a serde_json::Value,
        ) -> PortFuture<'a, ToolResult> {
            Box::pin(async move {
                *self.0.lock().unwrap() += 1;
                Ok(ToolResult {
                    success: true,
                    output: "ok".into(),
                })
            })
        }
    }
    struct FailedExecutor(&'static str);
    impl ToolExecutorPort for FailedExecutor {
        fn execute<'a>(
            &'a self,
            _task_id: Uuid,
            _tool: &'a str,
            _target: Option<&'a str>,
            _args: &'a serde_json::Value,
        ) -> PortFuture<'a, ToolResult> {
            Box::pin(async move {
                Ok(ToolResult {
                    success: false,
                    output: self.0.into(),
                })
            })
        }
    }
    #[derive(Default)]
    struct Events(Mutex<Vec<ReportEvent>>);
    impl ReporterPort for Events {
        fn report(&self, event: ReportEvent) {
            self.0.lock().unwrap().push(event);
        }
    }
    #[derive(Default)]
    struct History(Mutex<Vec<Evidence>>);
    impl HistoryRepository for History {
        fn append(&self, _task_id: Uuid, evidence: &Evidence) -> ApplicationResult<()> {
            self.0.lock().unwrap().push(evidence.clone());
            Ok(())
        }
    }

    #[test]
    fn chat_service_runs_observation_then_completion_without_tauri() {
        let planner = ScriptedPlanner(Mutex::new(0));
        let executor = FakeExecutor(Arc::new(Mutex::new(0)));
        let reporter = Events::default();
        let task = TaskSnapshot::new("sw1を診断");
        let answer =
            crate::block_on(ChatService::new(&planner, &executor, &reporter).answer(task)).unwrap();
        assert_eq!(answer, "診断完了");
        assert_eq!(*executor.0.lock().unwrap(), 1);
        let events = reporter.0.lock().unwrap();
        let phases: Vec<serde_json::Value> = events
            .iter()
            .filter_map(|event| match event {
                ReportEvent::Status { status, .. } => serde_json::from_str(status).ok(),
                _ => None,
            })
            .collect();
        assert_eq!(
            phases
                .iter()
                .map(|value| value["phase"].as_str().unwrap())
                .collect::<Vec<_>>(),
            vec!["計画", "実行", "計画"]
        );
        assert!(phases[1]["detail"]
            .as_str()
            .unwrap()
            .contains("show_state · sw1"));
        assert!(matches!(events.last(), Some(ReportEvent::Completed { .. })));
    }

    #[test]
    fn failed_tool_result_cannot_become_success_evidence_or_final_answer() {
        let planner = ScriptedPlanner(Mutex::new(0));
        let reporter = Events::default();
        let task = TaskSnapshot::new("sw1を診断");
        let result = crate::block_on(
            ChatService::new(
                &planner,
                &FailedExecutor("SSH authentication failed"),
                &reporter,
            )
            .answer(task),
        );
        let error = result.unwrap_err();
        assert!(error.message.contains("SSH authentication failed"));
        assert!(error.message.contains("設定情報のベンダー"));
        assert!(!reporter
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, ReportEvent::Evidence { .. })));
    }

    #[test]
    fn netmiko_authentication_failure_requests_vendor_check_but_other_errors_do_not() {
        for output in [
            "INFO: Connecting to device 192.168.50.1 (cisco_ios)...\nNetmiko Error: Authentication to device failed.\nDevice settings: cisco_ios 192.168.50.1:22\n\nAuthentication failed.\n",
            "Netmiko Error: Authentication to device failed.",
            "AUTHENTICATION FAILED.",
            r#"{"error":"Worker operation failed","error_code":"NetmikoAuthenticationException","op":"show","reason":"auth_failed","success":false}"#,
            "Connection timed out",
        ] {
            let planner = ScriptedPlanner(Mutex::new(0));
            let reporter = Events::default();
            let error = crate::block_on(
                ChatService::new(&planner, &FailedExecutor(output), &reporter)
                    .answer(TaskSnapshot::new("sw1を診断")),
            )
            .unwrap_err();
            assert!(error.message.contains(output));
            assert_eq!(error.message.contains("設定情報のベンダー"), output != "Connection timed out");
            assert_eq!(*planner.0.lock().unwrap(), 1);
            assert!(!reporter.0.lock().unwrap().iter().any(|event| matches!(
                event,
                ReportEvent::Evidence { .. } | ReportEvent::Completed { .. }
            )));
        }
    }

    #[test]
    fn invalid_input_tool_error_asks_user_instead_of_failing() {
        struct InvalidInputExecutor;
        impl ToolExecutorPort for InvalidInputExecutor {
            fn execute<'a>(
                &'a self,
                _task_id: Uuid,
                _tool: &'a str,
                _target: Option<&'a str>,
                _args: &'a serde_json::Value,
            ) -> crate::port::PortFuture<'a, ToolResult> {
                Box::pin(async {
                    Err(CoreError::invalid_input(
                        "ヤマハルータの確認対象LAN名（例: LAN1）を1つ指定してください。",
                    ))
                })
            }
        }
        let planner = ScriptedPlanner(Mutex::new(0));
        let reporter = Events::default();
        let response = crate::block_on(
            ChatService::new(&planner, &InvalidInputExecutor, &reporter).answer(TaskSnapshot::new(
                "NakaokuGW でUpになっているインターフェースを教えて",
            )),
        )
        .unwrap();
        assert_eq!(ChatOutcome::classify(&response), ChatOutcome::AwaitingUser);
        assert!(response.contains("ヤマハルータの確認対象LAN名"));
        assert!(!reporter
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|event| matches!(event, ReportEvent::Evidence { .. })));
    }

    #[test]
    fn change_service_requires_approval_and_records_evidence() {
        let calls = Arc::new(Mutex::new(0));
        let executor = FakeExecutor(calls.clone());
        let history = History::default();
        let mut plan = ChangeService::<FakeExecutor>::create_plan(
            "network_config",
            Some("sw1".into()),
            serde_json::json!({"command": "vlan 10"}),
            "ユーザーが設定変更を依頼",
        )
        .unwrap();
        let id = plan.plan_hash.clone();
        let service = ChangeService::new(&executor);
        assert!(crate::block_on(service.execute_and_record(
            Uuid::new_v4(),
            &mut plan,
            "wrong",
            &history
        ))
        .is_err());
        ChangeService::<FakeExecutor>::approve_plan(&mut plan, &id).unwrap();
        let result =
            crate::block_on(service.execute_and_record(Uuid::new_v4(), &mut plan, &id, &history))
                .unwrap();
        assert!(result.success);
        assert_eq!(*calls.lock().unwrap(), 1);
        assert_eq!(history.0.lock().unwrap().len(), 1);
    }
}
