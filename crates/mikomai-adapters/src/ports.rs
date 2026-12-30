//! Concrete adapter implementations of `mikomai_core::port` infrastructure traits.
use crate::error::{AdapterError, AdapterErrorKind};
use mikomai_core::error::{CoreError, CoreResult};
use mikomai_core::port::{SecretPort, SnmpTransportPort, StorePort};
use mikomai_store::SqliteStore;
use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

fn adapter_to_core(error: AdapterError) -> CoreError {
    match error.kind {
        AdapterErrorKind::InvalidInput => CoreError::invalid_input(error.message),
        AdapterErrorKind::NotFound => CoreError::not_found(error.message),
        AdapterErrorKind::Unavailable => CoreError::unsupported(error.message),
        AdapterErrorKind::Device => CoreError::protocol(error.message),
        _ => CoreError::internal(error.message),
    }
}

/// OS Keychain / Credential Manager implementation of `SecretPort`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsSecretPort;

impl SecretPort for OsSecretPort {
    fn load_device(&self, id: &str) -> CoreResult<mikomai_core::port::DeviceSecretValues> {
        let loaded = crate::secrets::load(id).map_err(adapter_to_core)?;
        Ok(mikomai_core::port::DeviceSecretValues {
            password: loaded.password.clone(),
            enable_password: loaded.enable_password.clone(),
            private_key: String::new(),
            passphrase: String::new(),
        })
    }

    fn load_snmp(&self, id: &str) -> CoreResult<mikomai_core::port::SnmpSecretValues> {
        let loaded = crate::secrets::load_snmp(id).map_err(adapter_to_core)?;
        Ok(mikomai_core::port::SnmpSecretValues {
            community: loaded.community.clone(),
            auth_passphrase: loaded.auth_passphrase.clone(),
            priv_passphrase: loaded.priv_passphrase.clone(),
        })
    }

    fn update_device(
        &self,
        id: &str,
        password: Option<&str>,
        enable_password: Option<&str>,
    ) -> CoreResult<()> {
        crate::secrets::update(id, password, enable_password).map_err(adapter_to_core)
    }

    fn update_snmp(
        &self,
        id: &str,
        community: Option<&str>,
        auth_passphrase: Option<&str>,
        priv_passphrase: Option<&str>,
    ) -> CoreResult<()> {
        crate::secrets::update_snmp(id, community, auth_passphrase, priv_passphrase)
            .map_err(adapter_to_core)
    }

    fn fingerprint(&self, id: &str) -> CoreResult<String> {
        crate::secrets::fingerprint(id).map_err(adapter_to_core)
    }

    fn is_keyring_disabled(&self) -> bool {
        crate::secrets::is_keyring_disabled()
    }

    fn set_keyring_disabled(&self, disabled: bool) {
        crate::secrets::set_keyring_disabled(disabled);
    }
}

/// SQLite WAL-backed implementation of `StorePort`.
#[derive(Clone)]
pub struct SqliteStorePort {
    store: SqliteStore,
}

impl SqliteStorePort {
    pub fn new(store: SqliteStore) -> Self {
        Self { store }
    }
}

impl StorePort for SqliteStorePort {
    fn load_document_json(&self, collection: &str) -> CoreResult<Option<String>> {
        self.store
            .load_document(collection)
            .map(|opt| opt.map(|v| v.to_string()))
            .map_err(CoreError::internal)
    }

    fn save_document_json(&self, collection: &str, json: &str) -> CoreResult<()> {
        let value = serde_json::from_str(json)
            .map_err(|e| CoreError::invalid_input(format!("invalid JSON document: {e}")))?;
        self.store
            .save_document(collection, &value)
            .map_err(CoreError::internal)
    }
}

/// Blocking UDP socket implementation of `SnmpTransportPort`.
#[derive(Debug, Default, Clone, Copy)]
pub struct UdpSnmpTransport;

impl SnmpTransportPort for UdpSnmpTransport {
    fn exchange(
        &self,
        remote: SocketAddr,
        payload: &[u8],
        timeout: Duration,
        retries: u8,
    ) -> CoreResult<Vec<u8>> {
        let local = if remote.is_ipv6() {
            "[::]:0"
        } else {
            "0.0.0.0:0"
        };
        let sock = UdpSocket::bind(local).map_err(|e| {
            CoreError::protocol(format!("SNMP UDP ソケット作成に失敗しました: {e}"))
        })?;
        sock.set_read_timeout(Some(timeout))
            .map_err(|e| CoreError::protocol(e.to_string()))?;
        let mut buf = vec![0u8; 65_535];
        let mut last_err = String::new();
        for _ in 0..=retries {
            if let Err(e) = sock.send_to(payload, remote) {
                last_err = format!("SNMP 送信エラー: {e}");
                continue;
            }
            match sock.recv_from(&mut buf) {
                Ok((n, _)) => {
                    buf.truncate(n);
                    return Ok(buf);
                }
                Err(e) => {
                    last_err = format!("SNMP 応答タイムアウトまたは受信エラー: {e}");
                }
            }
        }
        Err(CoreError::protocol(last_err))
    }
}
