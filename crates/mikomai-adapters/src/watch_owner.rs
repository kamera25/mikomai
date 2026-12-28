//! Cross-process ownership of a canonical store's watch scheduler.
use crate::error::{AdapterError, AdapterResult};
use std::{
    fs::{File, OpenOptions},
    path::Path,
};

pub struct WatchOwnerLease {
    _file: File,
}
impl WatchOwnerLease {
    pub fn try_acquire(database: &Path) -> AdapterResult<Self> {
        let database = std::fs::canonicalize(database)
            .map_err(|e| AdapterError::internal(format!("watch store path: {e}")))?;
        let mut name = database.as_os_str().to_owned();
        name.push(".watch-owner.lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(Path::new(&name))
            .map_err(|e| AdapterError::internal(format!("watch owner lock: {e}")))?;
        file.try_lock()
            .map_err(|_| AdapterError::internal("Watch scheduler is owned by another service"))?;
        Ok(Self { _file: file })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "subprocess helper"]
    fn child_owner_probe() {
        let path = std::env::var_os("MIKOMAI_TEST_WATCH_LEASE_PATH").expect("missing fixture path");
        let acquired = WatchOwnerLease::try_acquire(Path::new(&path)).is_ok();
        assert_eq!(
            acquired,
            std::env::var("MIKOMAI_TEST_WATCH_LEASE_EXPECT").unwrap() == "free"
        );
    }
    #[test]
    fn leases_exclude_other_handles_and_processes_until_release() {
        let path =
            std::env::temp_dir().join(format!("mikomai-test-watch-lease-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).unwrap();
        let check = |expected: &str| {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "watch_owner::tests::child_owner_probe",
                    "--nocapture",
                ])
                .env("MIKOMAI_TEST_WATCH_LEASE_PATH", &path)
                .env("MIKOMAI_TEST_WATCH_LEASE_EXPECT", expected)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        let lease = WatchOwnerLease::try_acquire(&path).unwrap();
        assert!(WatchOwnerLease::try_acquire(&path).is_err());
        check("held");
        drop(lease);
        check("free");
        assert!(WatchOwnerLease::try_acquire(&path).is_ok());
    }
}
