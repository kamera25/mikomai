//! Same-user Unix broker: one canonical embedded DB, including concurrent GUI/CLI.
use crate::portable_graph::*;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
const LIMIT: usize = 32 * 1024 * 1024;
pub fn socket_path(database: &Path) -> Result<PathBuf, String> {
    extern "C" {
        fn geteuid() -> u32;
    }
    let uid = unsafe { geteuid() };
    let root = PathBuf::from(format!("/tmp/mikomai-store-{uid}"));
    match std::fs::create_dir(&root) {
        Ok(()) => std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error.to_string()),
    }
    let metadata = std::fs::symlink_metadata(&root).map_err(|e| e.to_string())?;
    if !metadata.is_dir() || metadata.uid() != uid || metadata.mode() & 0o077 != 0 {
        return Err("canonical store socket directory has unsafe ownership/permissions".into());
    }
    let database = database.canonicalize().map_err(|e| e.to_string())?;
    let hash: String = Sha256::digest(database.as_os_str().as_encoded_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(root.join(format!("{hash}.sock")))
}
async fn read_frame(stream: &mut tokio::net::UnixStream) -> Result<Value, String> {
    let count = stream
        .read_u32()
        .await
        .map_err(|_| "store connection closed")? as usize;
    if count > LIMIT {
        return Err("store message exceeds limit".into());
    }
    let mut bytes = vec![0; count];
    stream
        .read_exact(&mut bytes)
        .await
        .map_err(|_| "store response incomplete")?;
    serde_json::from_slice(&bytes).map_err(|_| "invalid store response".into())
}
async fn write_frame(stream: &mut tokio::net::UnixStream, value: &Value) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err("store message exceeds limit".into());
    }
    stream
        .write_u32(bytes.len() as u32)
        .await
        .map_err(|_| "store write failed")?;
    stream
        .write_all(&bytes)
        .await
        .map_err(|_| "store write failed".into())
}
/// A remote connection retains its database identity and any ownership it takes
/// over. No process-global service or runtime is required for recovery.
pub struct BrokerClient {
    database: PathBuf,
    socket: PathBuf,
    recovered: tokio::sync::Mutex<Option<PortableGraph>>,
}
impl BrokerClient {
    pub fn new(database: PathBuf, socket: PathBuf) -> Self {
        Self {
            database,
            socket,
            recovered: tokio::sync::Mutex::new(None),
        }
    }
    pub fn shutdown_lease(&self) -> Option<StoreShutdownLease> {
        self.recovered
            .try_lock()
            .ok()
            .and_then(|state| state.as_ref().and_then(PortableGraph::shutdown_lease))
    }
    pub fn call<'a, T: DeserializeOwned + Send + 'a>(
        &'a self,
        method: &'a str,
        args: Value,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, String>> + Send + 'a>> {
        Box::pin(async move {
            tokio::time::timeout(std::time::Duration::from_secs(60), async {
                let mut recovered = self.recovered.lock().await;
                if let Some(graph) = recovered.as_ref() {
                    return decode(&dispatch(graph, method, &args).await?);
                }
                match tokio::net::UnixStream::connect(&self.socket).await {
                    Ok(stream) => {
                        drop(recovered);
                        exchange(stream, method, args).await
                    }
                    Err(_) => {
                        // No request bytes were sent. Reopening the embedded DB
                        // is safe; failures after exchange begins are never replayed.
                        let graph = Box::pin(PortableGraph::initialize_at(&self.database)).await?;
                        if graph.is_remote() {
                            drop(recovered);
                            call(&self.socket, method, args).await
                        } else {
                            let value = dispatch(&graph, method, &args).await;
                            *recovered = Some(graph);
                            decode(&value?)
                        }
                    }
                }
            })
            .await
            .map_err(|_| "unknown: canonical store deadline exceeded".to_string())?
        })
    }
}
pub async fn call<T: DeserializeOwned>(
    path: &Path,
    method: &str,
    args: Value,
) -> Result<T, String> {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let stream = tokio::net::UnixStream::connect(path)
            .await
            .map_err(|_| "canonical store owner unavailable")?;
        exchange(stream, method, args).await
    })
    .await
    .map_err(|_| "unknown: canonical store deadline exceeded".to_string())?
}
async fn exchange<T: DeserializeOwned>(
    mut stream: tokio::net::UnixStream,
    method: &str,
    args: Value,
) -> Result<T, String> {
    write_frame(
        &mut stream,
        &json!({"version":1,"method":method,"args":args}),
    )
    .await
    .map_err(|error| format!("unknown: {error}"))?;
    let value = read_frame(&mut stream)
        .await
        .map_err(|error| format!("unknown: {error}"))?;
    if value["version"] != 1 {
        return Err("unknown: unsupported store protocol".into());
    }
    if let Some(error) = value["error"].as_str() {
        return Err(error.into());
    }
    serde_json::from_value(value["value"].clone())
        .map_err(|_| "unknown: invalid store result".into())
}
/// Dropped by the last local connection, before its application runtime ends.
pub struct BrokerServer {
    stop: tokio::sync::watch::Sender<bool>,
}
impl Drop for BrokerServer {
    fn drop(&mut self) {
        self.stop.send_replace(true);
    }
}
pub fn serve(
    database: &Path,
    graph: PortableGraph,
) -> Result<std::sync::Arc<BrokerServer>, String> {
    let path = socket_path(database)?;
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    let listener = tokio::net::UnixListener::bind(&path).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;
    let (stop, mut closing) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        let mut requests = tokio::task::JoinSet::new();
        loop {
            tokio::select! {
                _ = closing.changed() => break,
                _ = requests.join_next(), if !requests.is_empty() => {},
                accepted = listener.accept() => {
                    let Ok((mut stream, _)) = accepted else { break };
                    let graph = graph.clone();
                    requests.spawn(async move {
                        let result = tokio::time::timeout(std::time::Duration::from_secs(60), async {
                            let request = read_frame(&mut stream).await?;
                            if request["version"] != 1 { return Err("unsupported store protocol".into()); }
                            dispatch(&graph, request["method"].as_str().unwrap_or(""), &request["args"]).await
                        }).await.unwrap_or_else(|_| Err("unknown: store request deadline exceeded".into()));
                        let response = match result {
                            Ok(value) => json!({"version":1,"value":value}),
                            Err(error) => json!({"version":1,"error":error}),
                        };
                        let _ = write_frame(&mut stream, &response).await;
                    });
                }
            }
        }
        drop(listener);
        // Finish requests already accepted; closing an owner must not abort a commit.
        while requests.join_next().await.is_some() {}
        let _ = std::fs::remove_file(path);
        // This graph has no BrokerServer guard, so no ownership cycle exists.
        // Dropping the final DB channel lets SurrealDB stop its own background tasks.
        drop(graph);
    });
    Ok(std::sync::Arc::new(BrokerServer { stop }))
}
fn encode<T: Serialize>(value: T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| e.to_string())
}
fn decode<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|e| e.to_string())
}
fn dispatch<'a>(
    graph: &'a PortableGraph,
    method: &'a str,
    args: &'a Value,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value, String>> + Send + 'a>> {
    Box::pin(async move {
        let text = |key: &str| args[key].as_str().unwrap_or("");
        match method {
            "ping" => Ok(Value::Null),
            "load_app_document" => encode(graph.load_app_document(text("table")).await?),
            "save_app_document" => encode(
                graph
                    .save_app_document(text("table"), &args["value"])
                    .await?,
            ),
            "merge_app_document" => encode(
                graph
                    .merge_app_document(text("table"), &args["previous"], &args["changed"])
                    .await?,
            ),
            "save_operation_state" => encode(graph.save_operation_state(&args["plans"]).await?),
            "approve_operation" => encode(graph.approve_operation(text("id"), text("hash")).await?),
            "reject_operation" => encode(graph.reject_operation(text("id"), text("hash")).await?),
            "claim_operation" => encode(graph.claim_operation(text("id"), text("hash")).await?),
            "replace_rag_document" => encode(
                graph
                    .replace_rag_document(
                        text("path"),
                        &decode::<Vec<RagChunkRecord>>(&args["chunks"])?,
                    )
                    .await?,
            ),
            "search_rag_vectors" => encode(
                graph
                    .search_rag_vectors(
                        &decode::<Vec<f32>>(&args["embedding"])?,
                        args["brand"].as_str(),
                    )
                    .await?,
            ),
            "search_rag_lexical" => encode(
                graph
                    .search_rag_lexical(text("query"), args["brand"].as_str())
                    .await?,
            ),
            "rag_document_chunks" => encode(graph.rag_document_chunks(text("path")).await?),
            "rag_document_hash" => encode(graph.rag_document_hash(text("path")).await?),
            "rag_document_hashes" => encode(graph.rag_document_hashes().await?),
            "ingest" => encode(graph.ingest(decode(&args["input"])?).await?),
            "state_snapshot" => encode(
                graph
                    .state_snapshot(text("id"), text("device"), text("resource"), text("scope"))
                    .await?,
            ),
            "fresh_arp_observation" => encode(graph.fresh_arp_observation(text("device")).await?),
            "latest_interface_observation" => encode(
                graph
                    .latest_interface_observation(text("device"), text("scope"))
                    .await?,
            ),
            "latest_router_observation" => encode(
                graph
                    .latest_router_observation(text("device"), text("table"))
                    .await?,
            ),
            "router_facts" => encode(graph.router_facts(text("table"), text("device")).await?),
            "query_network" => encode(graph.query_network(decode(&args["query"])?).await?),
            "find_endpoint" => encode(
                graph
                    .find_endpoint(
                        decode(&args["lookup"])?,
                        text("value"),
                        args["device"].as_str(),
                    )
                    .await?,
            ),
            "get_subgraph" => encode(graph.get_subgraph(decode(&args["request"])?).await?),
            _ => Err("unsupported canonical store request".into()),
        }
    })
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    #[tokio::test]
    async fn response_loss_after_write_is_unknown_and_never_reopens_or_replays() {
        let root = PathBuf::from("/tmp").join(format!("mk-broker-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let socket = root.join("server.sock");
        let listener = tokio::net::UnixListener::bind(&socket).unwrap();
        let database = root.join("must-not-be-created");
        let client = BrokerClient::new(database.clone(), socket);
        let received = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let request = read_frame(&mut stream).await.unwrap();
            assert_eq!(request["method"], "save_app_document");
            assert_eq!(request["args"]["value"]["marker"], "write-once");
            // Simulate a commit whose response was lost. No retry is authorized.
            drop(stream);
        });
        let error = client
            .call::<()>(
                "save_app_document",
                json!({"table":"settings","value":{"marker":"write-once"}}),
            )
            .await
            .unwrap_err();
        received.await.unwrap();
        assert!(error.starts_with("unknown:"), "{error}");
        assert!(
            !database.exists(),
            "request was replayed through ownership recovery"
        );
    }
}

#[cfg(test)]
mod owner_process_tests {
    use super::*;
    use std::io::{BufRead, Write};
    use std::process::{Command, Stdio};
    #[test]
    #[ignore = "subprocess fixture launched by the ownership transfer test"]
    fn owner_process_fixture() {
        let path = PathBuf::from(std::env::var("MIKOMAI_TEST_STORE_OWNER_PATH").unwrap());
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let graph = PortableGraph::initialize_at(&path).await.unwrap();
            graph
                .save_app_document("settings", &json!({"marker":"child-owner"}))
                .await
                .unwrap();
            let mut plan = mikomai_core::OperationPlan::new(
                "network_config",
                Some("fixture".into()),
                json!({"commands":["hostname fixture"]}),
                "test",
            )
            .unwrap();
            let hash = plan.plan_hash.clone();
            mikomai_core::OperationGate::approve(&mut plan, &hash).unwrap();
            let id = plan.id.to_string();
            graph
                .save_operation_state(&json!({id.clone():plan}))
                .await
                .unwrap();
            graph.claim_operation(&id, &hash).await.unwrap();
            println!("OWNER_READY {id} {hash}");
            std::io::stdout().flush().unwrap();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).unwrap();
        });
    }
    struct ChildOwner(std::process::Child);
    impl Drop for ChildOwner {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn surviving_process_reopens_committed_data_and_does_not_reclaim_unknown_operations() {
        let root = PathBuf::from("/tmp").join(format!("mk-owner-{}", uuid::Uuid::new_v4()));
        let mut child = ChildOwner(
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "store_broker::owner_process_tests::owner_process_fixture",
                    "--ignored",
                    "--nocapture",
                ])
                .env("MIKOMAI_TEST_STORE_OWNER_PATH", &root)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut output = std::io::BufReader::new(child.0.stdout.take().unwrap());
        let ready = loop {
            let mut line = String::new();
            assert!(
                output.read_line(&mut line).unwrap() > 0,
                "owner exited before startup"
            );
            if line.starts_with("OWNER_READY ") {
                break line;
            }
        };
        let parts: Vec<_> = ready.split_whitespace().collect();
        let (id, hash) = (parts[1].to_owned(), parts[2].to_owned());
        let client = PortableGraph::initialize_at(&root).await.unwrap();
        assert!(client.is_remote());
        assert_eq!(
            client.load_app_document("settings").await.unwrap().unwrap()["marker"],
            "child-owner"
        );
        assert_eq!(
            client
                .load_app_document("operations")
                .await
                .unwrap()
                .unwrap()[&id]["status"],
            "executing"
        );
        // Kill only the subprocess created above, with an acknowledged fixture DB.
        child.0.kill().unwrap();
        child.0.wait().unwrap();
        assert_eq!(
            client.load_app_document("settings").await.unwrap().unwrap()["marker"],
            "child-owner"
        );
        assert_eq!(
            client
                .load_app_document("operations")
                .await
                .unwrap()
                .unwrap()[&id]["status"],
            "unknown"
        );
        assert_eq!(
            client
                .load_app_document("approvals")
                .await
                .unwrap()
                .unwrap()[&id]["status"],
            "unknown"
        );
        assert!(client.claim_operation(&id, &hash).await.is_err());
        client
            .save_app_document("settings", &json!({"marker":"survivor"}))
            .await
            .unwrap();
        assert_eq!(
            client.load_app_document("settings").await.unwrap().unwrap()["marker"],
            "survivor"
        );
    }
}
