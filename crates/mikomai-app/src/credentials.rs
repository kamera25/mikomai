//! Ephemeral credential updates: secret fields are excluded from serialization.
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;
#[derive(Clone, Serialize, Deserialize)]
pub struct CredentialUpdate {
    pub connection_id: String,
    #[serde(skip)]
    pub password: Option<String>,
    #[serde(skip)]
    pub enable_password: Option<String>,
}
impl CredentialUpdate {
    pub(crate) fn validate(&self) -> Result<(), crate::error::AppError> {
        uuid::Uuid::parse_str(&self.connection_id).map_err(|_| {
            crate::error::AppError::new(
                crate::error::ErrorCode::InvalidInput,
                false,
                "invalid credential reference",
            )
        })?;
        Ok(())
    }
    pub(crate) fn apply(self, service: &crate::MikomaiService) -> crate::error::AppResult<()> {
        service
            .secrets()
            .update_device(
                &self.connection_id,
                self.password.as_deref(),
                self.enable_password.as_deref(),
            )
            .map_err(Into::into)
    }
}
impl Drop for CredentialUpdate {
    fn drop(&mut self) {
        if let Some(value) = &mut self.password {
            value.zeroize();
        }
        if let Some(value) = &mut self.enable_password {
            value.zeroize();
        }
    }
}

/// Ephemeral SNMP credential updates: secret fields are excluded from serialization and zeroized on drop.
#[derive(Clone, Serialize, Deserialize)]
pub struct SnmpCredentialUpdate {
    pub connection_id: String,
    #[serde(skip)]
    pub community: Option<String>,
    #[serde(skip)]
    pub auth_passphrase: Option<String>,
    #[serde(skip)]
    pub priv_passphrase: Option<String>,
}
impl SnmpCredentialUpdate {
    pub(crate) fn validate(&self) -> Result<(), crate::error::AppError> {
        uuid::Uuid::parse_str(&self.connection_id).map_err(|_| {
            crate::error::AppError::new(
                crate::error::ErrorCode::InvalidInput,
                false,
                "invalid credential reference",
            )
        })?;
        Ok(())
    }
    pub(crate) fn apply(self, service: &crate::MikomaiService) -> crate::error::AppResult<()> {
        service
            .secrets()
            .update_snmp(
                &self.connection_id,
                self.community.as_deref(),
                self.auth_passphrase.as_deref(),
                self.priv_passphrase.as_deref(),
            )
            .map_err(Into::into)
    }
}
impl Drop for SnmpCredentialUpdate {
    fn drop(&mut self) {
        if let Some(value) = &mut self.community {
            value.zeroize();
        }
        if let Some(value) = &mut self.auth_passphrase {
            value.zeroize();
        }
        if let Some(value) = &mut self.priv_passphrase {
            value.zeroize();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secrets_are_excluded_from_command_serialization_and_invalid_input_is_rejected() {
        let engine = crate::api::test_engine();
        let update = CredentialUpdate {
            connection_id: uuid::Uuid::new_v4().to_string(),
            password: Some("secret-password".into()),
            enable_password: Some("secret-enable".into()),
        };
        let serialized =
            serde_json::to_string(&crate::api::Command::UpdateCredentials { update }).unwrap();
        assert!(!serialized.contains("secret-") && !serialized.contains("password"));
        assert_eq!(
            engine
                .submit(crate::api::Command::UpdateCredentials {
                    update: CredentialUpdate {
                        connection_id: "bad-id".into(),
                        password: Some("secret".into()),
                        enable_password: None
                    }
                })
                .unwrap_err()
                .code,
            crate::error::ErrorCode::InvalidInput
        );
    }
}

#[cfg(all(test, target_os = "macos"))]
mod os_contract_tests {
    use super::*;
    struct Cleanup(std::sync::Arc<dyn mikomai_core::port::SecretPort>, String);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = self.0.update_device(&self.1, Some(""), Some(""));
        }
    }
    fn update(
        engine: &std::sync::Arc<crate::api::Engine>,
        id: &str,
        password: Option<&str>,
        enable: Option<&str>,
    ) {
        let task = engine
            .submit(crate::api::Command::UpdateCredentials {
                update: CredentialUpdate {
                    connection_id: id.into(),
                    password: password.map(str::to_owned),
                    enable_password: enable.map(str::to_owned),
                },
            })
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let snapshot = engine.query(&task).unwrap();
            if snapshot.state.is_terminal() {
                assert_eq!(snapshot.state, crate::api::TaskState::Completed);
                let journal = serde_json::to_string(&snapshot).unwrap();
                assert!(
                    !journal.contains("fixture-password") && !journal.contains("fixture-enable")
                );
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    #[test]
    #[ignore = "explicit disposable OS credential store contract"]
    fn typed_updates_preserve_omitted_fields_clear_empty_fields_and_never_journal_secrets() {
        let engine = crate::api::test_engine();
        let id = uuid::Uuid::new_v4().to_string();
        let secrets = engine.service.secrets();
        let _cleanup = Cleanup(secrets.clone(), id.clone());
        update(
            &engine,
            &id,
            Some("fixture-password 日本語"),
            Some("fixture-enable"),
        );
        let stored = secrets.load_device(&id).unwrap();
        assert!(
            stored.password == "fixture-password 日本語"
                && stored.enable_password == "fixture-enable"
        );
        update(&engine, &id, None, Some(""));
        let stored = secrets.load_device(&id).unwrap();
        assert!(stored.password == "fixture-password 日本語" && stored.enable_password.is_empty());
        update(&engine, &id, Some(""), None);
        let stored = secrets.load_device(&id).unwrap();
        assert!(stored.password.is_empty() && stored.enable_password.is_empty());
        let all_tasks = engine
            .service
            .load_document("tasks")
            .unwrap()
            .unwrap()
            .to_string();
        assert!(!all_tasks.contains("fixture-password") && !all_tasks.contains("fixture-enable"));
    }
}
