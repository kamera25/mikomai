//! Persistent JSONL worker. Only an explicit/bundled executable is launched.
use crate::error::{AdapterError, AdapterResult};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::{watch, Mutex},
};
use zeroize::Zeroize;

struct Process {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
pub struct DeviceWorker {
    executable: PathBuf,
    process: Mutex<Option<Process>>,
}
#[derive(Clone, Debug)]
pub struct WorkerResult {
    pub status: String,
    pub payload: Value,
}
impl DeviceWorker {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            executable: path.into(),
            process: Mutex::new(None),
        }
    }
    pub async fn execute(
        &self,
        mut request: Value,
        secrets: &[String],
        mut cancel: watch::Receiver<bool>,
    ) -> AdapterResult<WorkerResult> {
        let id = uuid::Uuid::new_v4().to_string();
        let timeout = request["timeout"]
            .as_f64()
            .filter(|n| n.is_finite() && *n > 0. && *n <= 300.)
            .ok_or_else(|| AdapterError::invalid_input("invalid worker timeout"))?;
        request["id"] = json!(id);
        request["version"] = json!(1);
        let mut slot = tokio::select! { guard=self.process.lock()=>guard, _=cancel.changed()=>return Ok(WorkerResult{status:"cancelled".into(),payload:Value::Null}) };
        if *cancel.borrow() {
            return Ok(WorkerResult {
                status: "cancelled".into(),
                payload: Value::Null,
            });
        }
        if slot.is_none() {
            if !self.executable.is_absolute() {
                return Err(AdapterError::internal(
                    "worker executable must be an absolute path",
                ));
            }
            let mut child = Command::new(&self.executable)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()
                .map_err(|err| {
                    AdapterError::internal(format!(
                        "could not start bundled device worker ({}): {err}",
                        self.executable.display()
                    ))
                })?;
            let input = child
                .stdin
                .take()
                .ok_or_else(|| AdapterError::invalid_input("worker stdin unavailable"))?;
            let output = BufReader::new(
                child
                    .stdout
                    .take()
                    .ok_or_else(|| AdapterError::invalid_input("worker stdout unavailable"))?,
            );
            *slot = Some(Process {
                child,
                input,
                output,
            });
        }
        let process = slot
            .as_mut()
            .ok_or_else(|| AdapterError::invalid_input("worker process unavailable"))?;
        let mut wire =
            serde_json::to_vec(&request).map_err(|e| AdapterError::internal(e.to_string()))?;
        wire.push(b'\n');
        let change = matches!(request["op"].as_str(), Some("config" | "console"));
        let dispatched = process.input.write_all(&wire).await;
        wire.zeroize();
        crate::secrets::wipe(&mut request);
        drop(request);
        if dispatched.is_err() {
            let _ = process.child.kill().await;
            *slot = None;
            return Ok(WorkerResult {
                status: if change { "unknown" } else { "failed" }.into(),
                payload: json!({"error":"worker input failed"}),
            });
        }
        let read = async {
            let mut sent = false;
            loop {
                let mut bytes = Vec::new();
                // read_until is bounded with take so an untrusted worker cannot allocate indefinitely.
                use tokio::io::AsyncReadExt;
                let n = (&mut process.output)
                    .take(8 * 1024 * 1024 + 1)
                    .read_until(b'\n', &mut bytes)
                    .await
                    .map_err(|_| "worker read failed")?;
                if n == 0 || n > 8 * 1024 * 1024 || bytes.last() != Some(&b'\n') {
                    return Err("worker output unavailable or oversized");
                }
                let text = String::from_utf8(bytes).map_err(|_| "worker output not UTF-8")?;
                let response: Value =
                    serde_json::from_str(&text).map_err(|_| "invalid worker JSON")?;
                if response["version"] != 1 || response["id"] != id {
                    return Err("worker protocol mismatch");
                }
                if response["phase"] == "sending" {
                    sent = true;
                    continue;
                }
                let mut status = response["status"]
                    .as_str()
                    .filter(|s| matches!(*s, "completed" | "failed" | "cancelled"))
                    .ok_or("invalid worker status")?
                    .to_owned();
                if change && sent && status == "failed" {
                    status = "unknown".into();
                }
                let mut payload = response
                    .get("payload")
                    .cloned()
                    .unwrap_or_else(|| json!({"error":response["error"]}));
                redact_payload(&mut payload, secrets);
                return Ok(WorkerResult { status, payload });
            }
        };
        let outcome = tokio::select! {
            response=tokio::time::timeout(Duration::from_secs_f64(timeout),read)=>match response {Ok(v)=>v,Err(_)=>Err("worker deadline exceeded")},
            _=cancel.changed()=>Err("worker cancelled"),
        };
        match outcome {
            Ok(result) => Ok(result),
            Err(error) => {
                let interrupt = json!({"version":1,"id":id,"op":"cancel"}).to_string() + "\n";
                let _ = tokio::time::timeout(
                    Duration::from_millis(100),
                    process.input.write_all(interrupt.as_bytes()),
                )
                .await;
                tokio::time::sleep(Duration::from_millis(100)).await;
                let _ = process.child.kill().await;
                let _ = process.child.wait().await;
                *slot = None;
                Ok(WorkerResult {
                    status: if change {
                        "unknown"
                    } else if *cancel.borrow() {
                        "cancelled"
                    } else {
                        "failed"
                    }
                    .into(),
                    payload: json!({"error":error}),
                })
            }
        }
    }
}

fn redact_payload(value: &mut Value, secrets: &[String]) {
    match value {
        Value::String(text) => {
            for secret in secrets.iter().filter(|s| !s.is_empty()) {
                *text = text.replace(secret, "[redacted]");
            }
            *text = text
                .lines()
                .map(|line| {
                    if line.split_whitespace().any(|word| {
                        matches!(
                            word.to_ascii_lowercase().as_str(),
                            "password" | "secret" | "community"
                        )
                    }) {
                        "[redacted configuration]"
                    } else {
                        line
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
        Value::Array(values) => values.iter_mut().for_each(|v| redact_payload(v, secrets)),
        Value::Object(values) => values.values_mut().for_each(|v| redact_payload(v, secrets)),
        _ => {}
    }
}

pub fn bundled_worker_filename_for(os: &str, arch: &str) -> String {
    let arch_tag = match arch {
        "aarch64" | "arm64" => "arm64",
        _ => "x64",
    };
    match os {
        "windows" => format!("mikomai-device-worker-windows-{arch_tag}.exe"),
        "macos" => format!("mikomai-device-worker-macos-{arch_tag}"),
        "linux" => format!("mikomai-device-worker-linux-{arch_tag}"),
        other => format!("mikomai-device-worker-{other}-{arch_tag}"),
    }
}

pub fn bundled_worker_filename() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "aarch64") => "mikomai-device-worker-windows-arm64.exe",
        ("windows", _) => "mikomai-device-worker-windows-x64.exe",
        ("macos", "aarch64") => "mikomai-device-worker-macos-arm64",
        ("macos", _) => "mikomai-device-worker-macos-x64",
        ("linux", "aarch64") => "mikomai-device-worker-linux-arm64",
        ("linux", _) => "mikomai-device-worker-linux-x64",
        _ => "mikomai-device-worker-unknown-x64",
    }
}

fn candidate_paths_for_executable(executable: &Path, filename: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let Some(parent) = executable.parent() else {
        return candidates;
    };
    #[cfg(target_os = "windows")]
    {
        candidates.push(parent.join(filename));
        candidates.push(parent.join("resources").join(filename));
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(parent.join("../Resources").join(filename));
        candidates.push(parent.join(filename));
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        candidates.push(parent.join(filename));
        candidates.push(parent.join("resources").join(filename));
    }
    // In Cargo development builds (`target/<profile>/...`), also locate workers
    // built under `target/<profile>` or sibling profile directories.
    let mut cursor = Some(parent);
    for _ in 0..6 {
        let Some(dir) = cursor else {
            break;
        };
        if dir.file_name().and_then(|n| n.to_str()) == Some("target") {
            for profile in ["dev-release", "release", "debug"] {
                let candidate = dir.join(profile).join(filename);
                if !candidates.contains(&candidate) {
                    candidates.push(candidate);
                }
            }
            break;
        }
        cursor = dir.parent();
    }
    candidates
}

pub fn bundled_path() -> AdapterResult<PathBuf> {
    if let Some(path) = std::env::var_os("MIKOMAI_DEVICE_WORKER").filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    let executable = std::env::current_exe().map_err(|e| AdapterError::internal(e.to_string()))?;
    if executable.parent().is_none() {
        return Err(AdapterError::invalid_input("executable path unavailable"));
    }
    let filename = bundled_worker_filename();
    let candidates = candidate_paths_for_executable(&executable, filename);
    candidates.into_iter().find(|p| p.is_file()).ok_or_else(|| {
        AdapterError::unavailable(
            "bundled device worker is missing; configure an explicit absolute MIKOMAI_DEVICE_WORKER path for development",
        )
    })
}

pub struct WorkerPool {
    workers: Vec<Arc<DeviceWorker>>,
    next: std::sync::atomic::AtomicUsize,
}
impl WorkerPool {
    pub fn new(path: &Path) -> Self {
        Self {
            workers: (0..5).map(|_| Arc::new(DeviceWorker::at(path))).collect(),
            next: std::sync::atomic::AtomicUsize::new(0),
        }
    }
    pub fn next(&self) -> Arc<DeviceWorker> {
        self.workers
            [self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % self.workers.len()]
        .clone()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[tokio::test]
    async fn persistent_worker_redacts_bounds_restarts_and_never_retries_changes() {
        use std::os::unix::fs::PermissionsExt;
        let path =
            std::env::temp_dir().join(format!("mikomai-worker-fixture-{}", uuid::Uuid::new_v4()));
        std::fs::write(&path,r#"#!/usr/bin/python3
import sys,json,time,os
for line in sys.stdin:
 r=json.loads(line)
 if r['op']=='cancel': continue
 if r.get('mode')=='hang':
  print(json.dumps({'version':1,'id':r['id'],'phase':'sending'}),flush=True)
  time.sleep(5)
 elif r.get('mode')=='crash': sys.exit(7)
 else: print(json.dumps({'version':1,'id':r['id'],'status':'completed','payload':{'pid':os.getpid(),'output':r.get('credentials',{}).get('password','ok')}}),flush=True)
"#).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        let worker = DeviceWorker::at(&path);
        let (_keep, cancel) = watch::channel(false);
        let first = worker
            .execute(
                json!({"op":"show","timeout":2,"credentials":{"password":"a\"日本語\nsecret"}}),
                &["a\"日本語\nsecret".into()],
                cancel.clone(),
            )
            .await
            .unwrap();
        assert_eq!(first.status, "completed");
        assert_eq!(first.payload["output"], "[redacted]");
        let second = worker
            .execute(json!({"op":"show","timeout":2}), &[], cancel.clone())
            .await
            .unwrap();
        assert_eq!(first.payload["pid"], second.payload["pid"]);
        let timeout = worker
            .execute(
                json!({"op":"config","mode":"hang","timeout":0.1}),
                &[],
                cancel.clone(),
            )
            .await
            .unwrap();
        assert_eq!(timeout.status, "unknown");
        let restarted = worker
            .execute(json!({"op":"show","timeout":2}), &[], cancel.clone())
            .await
            .unwrap();
        assert_ne!(first.payload["pid"], restarted.payload["pid"]);
        let crashed = worker
            .execute(
                json!({"op":"config","mode":"crash","timeout":2}),
                &[],
                cancel.clone(),
            )
            .await
            .unwrap();
        assert_eq!(crashed.status, "unknown");
        let (stop, c) = watch::channel(false);
        stop.send(true).unwrap();
        assert_eq!(
            worker
                .execute(json!({"op":"show","timeout":2}), &[], c)
                .await
                .unwrap()
                .status,
            "cancelled"
        );
        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod naming_tests {
    use super::*;

    #[test]
    fn bundled_worker_filename_matches_platform() {
        assert_eq!(
            bundled_worker_filename_for("macos", "aarch64"),
            "mikomai-device-worker-macos-arm64"
        );
        assert_eq!(
            bundled_worker_filename_for("macos", "x86_64"),
            "mikomai-device-worker-macos-x64"
        );
        assert_eq!(
            bundled_worker_filename_for("windows", "x86_64"),
            "mikomai-device-worker-windows-x64.exe"
        );
        assert_eq!(
            bundled_worker_filename_for("windows", "aarch64"),
            "mikomai-device-worker-windows-arm64.exe"
        );
        assert_eq!(
            bundled_worker_filename_for("linux", "x86_64"),
            "mikomai-device-worker-linux-x64"
        );
        assert_eq!(
            bundled_worker_filename_for("linux", "aarch64"),
            "mikomai-device-worker-linux-arm64"
        );
        assert_eq!(
            bundled_worker_filename(),
            bundled_worker_filename_for(std::env::consts::OS, std::env::consts::ARCH)
        );
    }

    #[test]
    fn candidate_paths_cover_cargo_profiles_and_test_binaries() {
        let filename = "mikomai-device-worker-macos-arm64";
        let cli_candidates = candidate_paths_for_executable(
            Path::new("/repo/target/dev-release/mikomai-cli"),
            filename,
        );
        assert!(cli_candidates.contains(&PathBuf::from(
            "/repo/target/dev-release/mikomai-device-worker-macos-arm64"
        )));
        assert!(cli_candidates.contains(&PathBuf::from(
            "/repo/target/debug/mikomai-device-worker-macos-arm64"
        )));
        assert!(cli_candidates.contains(&PathBuf::from(
            "/repo/target/release/mikomai-device-worker-macos-arm64"
        )));

        let test_candidates = candidate_paths_for_executable(
            Path::new("/repo/target/debug/build/mikomai-adapters/abc/out/test-bin"),
            filename,
        );
        assert!(test_candidates.contains(&PathBuf::from(
            "/repo/target/debug/mikomai-device-worker-macos-arm64"
        )));
    }
}
