//! Built-in pure-Rust SNMP client (v1, v2c, v3) supporting Get, GetNext, GetBulk, and Walk.
//!
//! No external `snmpwalk` / `net-snmp` binary is required.

use crate::error::{CoreError, CoreResult};
use crate::snmp_crypto::{aes128_cfb_decrypt, aes128_cfb_encrypt, AuthAlg};
use serde::{Deserialize, Serialize};
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::Duration;

// ASN.1 BER tags
const TAG_INT: u8 = 0x02;
const TAG_OCTET: u8 = 0x04;
const TAG_NULL: u8 = 0x05;
const TAG_OID: u8 = 0x06;
const TAG_SEQ: u8 = 0x30;
const TAG_IP_ADDR: u8 = 0x40;
const TAG_COUNTER32: u8 = 0x41;
const TAG_GAUGE32: u8 = 0x42;
const TAG_TIMETICKS: u8 = 0x43;
const TAG_OPAQUE: u8 = 0x44;
const TAG_COUNTER64: u8 = 0x46;
const TAG_NO_SUCH_OBJECT: u8 = 0x80;
const TAG_NO_SUCH_INSTANCE: u8 = 0x81;
const TAG_END_OF_MIB: u8 = 0x82;

const PDU_GET: u8 = 0xA0;
const PDU_GET_NEXT: u8 = 0xA1;
const PDU_GET_RESPONSE: u8 = 0xA2;
const PDU_GET_BULK: u8 = 0xA5;
const PDU_REPORT: u8 = 0xA8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SnmpVersion {
    V1,
    V2c,
    V3,
}

impl SnmpVersion {
    pub fn parse(s: &str) -> CoreResult<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "v1" | "1" => Ok(Self::V1),
            "v2c" | "2c" | "2" => Ok(Self::V2c),
            "v3" | "3" => Ok(Self::V3),
            other => Err(CoreError::invalid_input(format!(
                "未対応の SNMP バージョンです: {other}"
            ))),
        }
    }
    fn wire_version(self) -> i64 {
        match self {
            Self::V1 => 0,
            Self::V2c => 1,
            Self::V3 => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnmpSecurityLevel {
    #[serde(rename = "noAuthNoPriv")]
    NoAuthNoPriv,
    #[serde(rename = "authNoPriv")]
    AuthNoPriv,
    #[serde(rename = "authPriv")]
    AuthPriv,
}

impl SnmpSecurityLevel {
    pub fn parse(s: &str) -> CoreResult<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "noauthnopriv" | "none" => Ok(Self::NoAuthNoPriv),
            "authnopriv" | "auth" => Ok(Self::AuthNoPriv),
            "authpriv" | "priv" => Ok(Self::AuthPriv),
            other => Err(CoreError::invalid_input(format!(
                "未対応の SNMPv3 セキュリティレベルです: {other}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnmpAuthProtocol {
    #[serde(rename = "MD5")]
    Md5,
    #[serde(rename = "SHA1")]
    Sha1,
    #[serde(rename = "SHA256")]
    Sha256,
}

impl SnmpAuthProtocol {
    pub fn parse(s: &str) -> CoreResult<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "MD5" => Ok(Self::Md5),
            "SHA1" | "SHA" | "SHA-1" => Ok(Self::Sha1),
            "SHA256" | "SHA-256" => Ok(Self::Sha256),
            other => Err(CoreError::invalid_input(format!(
                "未対応の SNMPv3 認証プロトコルです: {other}"
            ))),
        }
    }
    fn alg(self) -> AuthAlg {
        match self {
            Self::Md5 => AuthAlg::Md5,
            Self::Sha1 => AuthAlg::Sha1,
            Self::Sha256 => AuthAlg::Sha256,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnmpPrivProtocol {
    #[serde(rename = "DES")]
    Des,
    #[serde(rename = "AES128")]
    Aes128,
}

impl SnmpPrivProtocol {
    pub fn parse(s: &str) -> CoreResult<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "DES" => Ok(Self::Des),
            "AES128" | "AES" | "AES-128" => Ok(Self::Aes128),
            other => Err(CoreError::invalid_input(format!(
                "未対応の SNMPv3 暗号化プロトコルです: {other}"
            ))),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SnmpTarget {
    pub host: String,
    pub port: u16,
    pub version: SnmpVersion,
    pub community: String,
    pub v3_username: String,
    pub v3_security_level: SnmpSecurityLevel,
    pub v3_auth_protocol: SnmpAuthProtocol,
    pub v3_auth_passphrase: String,
    pub v3_priv_protocol: SnmpPrivProtocol,
    pub v3_priv_passphrase: String,
    pub v3_context_name: String,
    pub timeout: Duration,
    pub retries: u8,
    pub max_repetitions: u32,
}

impl Default for SnmpTarget {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 161,
            version: SnmpVersion::V2c,
            community: "public".into(),
            v3_username: String::new(),
            v3_security_level: SnmpSecurityLevel::AuthPriv,
            v3_auth_protocol: SnmpAuthProtocol::Sha256,
            v3_auth_passphrase: String::new(),
            v3_priv_protocol: SnmpPrivProtocol::Aes128,
            v3_priv_passphrase: String::new(),
            v3_context_name: String::new(),
            timeout: Duration::from_secs(3),
            retries: 1,
            max_repetitions: 25,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum SnmpValue {
    Integer(i64),
    OctetString(Vec<u8>),
    Null,
    ObjectIdentifier(Vec<u32>),
    IpAddress([u8; 4]),
    Counter32(u32),
    Gauge32(u32),
    TimeTicks(u32),
    Opaque(Vec<u8>),
    Counter64(u64),
    NoSuchObject,
    NoSuchInstance,
    EndOfMibView,
    Unknown { tag: u8, data: Vec<u8> },
}

impl SnmpValue {
    pub fn display_value(&self) -> String {
        match self {
            Self::Integer(v) => v.to_string(),
            Self::OctetString(bytes) => format_octet_string(bytes),
            Self::Null => "NULL".into(),
            Self::ObjectIdentifier(parts) => format_oid(parts),
            Self::IpAddress(b) => format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]),
            Self::Counter32(v) => v.to_string(),
            Self::Gauge32(v) => v.to_string(),
            Self::TimeTicks(v) => format!("{v} ({})", format_timeticks(*v)),
            Self::Opaque(b) => format_hex(b),
            Self::Counter64(v) => v.to_string(),
            Self::NoSuchObject => "No Such Object".into(),
            Self::NoSuchInstance => "No Such Instance".into(),
            Self::EndOfMibView => "End of MIB View".into(),
            Self::Unknown { tag, data } => format!("0x{tag:02x}:{}", format_hex(data)),
        }
    }
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Integer(_) => "INTEGER",
            Self::OctetString(_) => "STRING",
            Self::Null => "NULL",
            Self::ObjectIdentifier(_) => "OID",
            Self::IpAddress(_) => "IpAddress",
            Self::Counter32(_) => "Counter32",
            Self::Gauge32(_) => "Gauge32",
            Self::TimeTicks(_) => "Timeticks",
            Self::Opaque(_) => "Opaque",
            Self::Counter64(_) => "Counter64",
            Self::NoSuchObject => "NoSuchObject",
            Self::NoSuchInstance => "NoSuchInstance",
            Self::EndOfMibView => "EndOfMibView",
            Self::Unknown { .. } => "Unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnmpVarBind {
    pub oid: String,
    pub value_type: String,
    pub value: String,
    #[serde(skip)]
    pub oid_parts: Vec<u32>,
    #[serde(skip)]
    pub raw_value: Option<SnmpValue>,
}

impl SnmpVarBind {
    fn from_parts(oid_parts: Vec<u32>, value: SnmpValue) -> Self {
        let oid = format_oid(&oid_parts);
        let value_type = value.type_name().to_string();
        let display = value.display_value();
        Self {
            oid,
            value_type,
            value: display,
            oid_parts,
            raw_value: Some(value),
        }
    }
}

// ---------------------------------------------------------------------------
// OID helpers
// ---------------------------------------------------------------------------

pub fn parse_oid(input: &str) -> CoreResult<Vec<u32>> {
    let trimmed = input.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        return Err(CoreError::invalid_input("OID が空です"));
    }
    let mut parts = Vec::new();
    for seg in trimmed.split('.') {
        let num = seg
            .parse::<u32>()
            .map_err(|_| CoreError::invalid_input(format!("OID の数値が不正です: {input}")))?;
        parts.push(num);
    }
    if parts.len() < 2 {
        return Err(CoreError::invalid_input(format!(
            "OID は少なくとも2つの数値を含めてください: {input}"
        )));
    }
    if parts[0] > 2 || (parts[0] < 2 && parts[1] >= 40) {
        return Err(CoreError::invalid_input(format!(
            "OID の先頭アークが不正です: {input}"
        )));
    }
    Ok(parts)
}

pub fn format_oid(parts: &[u32]) -> String {
    parts
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(".")
}

fn oid_is_prefix(prefix: &[u32], oid: &[u32]) -> bool {
    oid.len() >= prefix.len() && &oid[..prefix.len()] == prefix
}

fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn format_octet_string(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        if s.chars()
            .all(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t'))
        {
            return s.to_string();
        }
    }
    format_hex(bytes)
}

fn format_timeticks(ticks: u32) -> String {
    let total_secs = ticks / 100;
    let days = total_secs / 86_400;
    let hours = (total_secs % 86_400) / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    let centis = ticks % 100;
    if days > 0 {
        format!("{days}d {hours:02}:{mins:02}:{secs:02}.{centis:02}")
    } else {
        format!("{hours:02}:{mins:02}:{secs:02}.{centis:02}")
    }
}

// ---------------------------------------------------------------------------
// ASN.1 BER encoding / decoding
// ---------------------------------------------------------------------------

fn ber_len(len: usize, out: &mut Vec<u8>) {
    if len < 0x80 {
        out.push(len as u8);
    } else if len <= 0xff {
        out.push(0x81);
        out.push(len as u8);
    } else if len <= 0xffff {
        out.push(0x82);
        out.push((len >> 8) as u8);
        out.push(len as u8);
    } else {
        out.push(0x83);
        out.push((len >> 16) as u8);
        out.push((len >> 8) as u8);
        out.push(len as u8);
    }
}

fn ber_tlv(tag: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 6);
    out.push(tag);
    ber_len(payload.len(), &mut out);
    out.extend_from_slice(payload);
    out
}

fn ber_int(value: i64) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    let mut start = 0;
    while start < 7 {
        let next = bytes[start + 1];
        if (bytes[start] == 0x00 && next & 0x80 == 0) || (bytes[start] == 0xff && next & 0x80 != 0)
        {
            start += 1;
        } else {
            break;
        }
    }
    ber_tlv(TAG_INT, &bytes[start..])
}

fn ber_octet(bytes: &[u8]) -> Vec<u8> {
    ber_tlv(TAG_OCTET, bytes)
}

fn ber_null() -> Vec<u8> {
    vec![TAG_NULL, 0x00]
}

fn ber_oid(parts: &[u32]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(parts.len() * 2);
    if parts.len() >= 2 {
        payload.push((parts[0] * 40 + parts[1]) as u8);
        for &arc in &parts[2..] {
            encode_base128(arc, &mut payload);
        }
    }
    ber_tlv(TAG_OID, &payload)
}

fn encode_base128(mut value: u32, out: &mut Vec<u8>) {
    let mut tmp = [0u8; 5];
    let mut idx = 4;
    tmp[idx] = (value & 0x7f) as u8;
    value >>= 7;
    while value > 0 {
        idx -= 1;
        tmp[idx] = ((value & 0x7f) as u8) | 0x80;
        value >>= 7;
    }
    out.extend_from_slice(&tmp[idx..]);
}

fn ber_seq(items: &[Vec<u8>]) -> Vec<u8> {
    let mut body = Vec::new();
    for item in items {
        body.extend_from_slice(item);
    }
    ber_tlv(TAG_SEQ, &body)
}

fn decode_tlv(input: &[u8]) -> CoreResult<(u8, &[u8], &[u8])> {
    if input.len() < 2 {
        return Err(CoreError::protocol("ASN.1 BER データが短すぎます"));
    }
    let tag = input[0];
    let first_len = input[1];
    let (len, header) = if first_len < 0x80 {
        (first_len as usize, 2usize)
    } else {
        let count = (first_len & 0x7f) as usize;
        if count == 0 || count > 4 || input.len() < 2 + count {
            return Err(CoreError::protocol("ASN.1 BER 長さフィールドが不正です"));
        }
        let mut len = 0usize;
        for &b in &input[2..2 + count] {
            len = (len << 8) | (b as usize);
        }
        (len, 2 + count)
    };
    if input.len() < header + len {
        return Err(CoreError::protocol(
            "ASN.1 BER ペイロードが途中で切れています",
        ));
    }
    Ok((tag, &input[header..header + len], &input[header + len..]))
}

fn decode_int(payload: &[u8]) -> CoreResult<i64> {
    if payload.is_empty() || payload.len() > 8 {
        return Err(CoreError::protocol("BER INTEGER 長が不正です"));
    }
    let mut val = if payload[0] & 0x80 != 0 { -1i64 } else { 0i64 };
    for &b in payload {
        val = (val << 8) | (b as i64);
    }
    Ok(val)
}

fn decode_uint(payload: &[u8]) -> CoreResult<u64> {
    if payload.is_empty() || payload.len() > 9 {
        return Err(CoreError::protocol("BER unsigned integer 長が不正です"));
    }
    let mut val = 0u64;
    for &b in payload {
        val = (val << 8) | (b as u64);
    }
    Ok(val)
}

fn decode_oid(payload: &[u8]) -> CoreResult<Vec<u32>> {
    if payload.is_empty() {
        return Err(CoreError::protocol("BER OID が空です"));
    }
    let first = payload[0] as u32;
    let mut parts = if first < 40 {
        vec![0, first]
    } else if first < 80 {
        vec![1, first - 40]
    } else {
        vec![2, first - 80]
    };
    let mut i = 1usize;
    while i < payload.len() {
        let mut arc = 0u32;
        let mut cont = true;
        let mut steps = 0;
        while cont {
            if i >= payload.len() || steps >= 5 {
                return Err(CoreError::protocol("BER OID サブ識別子が不正です"));
            }
            let b = payload[i];
            i += 1;
            arc = arc
                .checked_shl(7)
                .ok_or_else(|| CoreError::protocol("BER OID オーバーフロー"))?
                | ((b & 0x7f) as u32);
            cont = b & 0x80 != 0;
            steps += 1;
        }
        parts.push(arc);
    }
    Ok(parts)
}

fn decode_value(tag: u8, payload: &[u8]) -> CoreResult<SnmpValue> {
    Ok(match tag {
        TAG_INT => SnmpValue::Integer(decode_int(payload)?),
        TAG_OCTET => SnmpValue::OctetString(payload.to_vec()),
        TAG_NULL => SnmpValue::Null,
        TAG_OID => SnmpValue::ObjectIdentifier(decode_oid(payload)?),
        TAG_IP_ADDR if payload.len() == 4 => {
            SnmpValue::IpAddress([payload[0], payload[1], payload[2], payload[3]])
        }
        TAG_COUNTER32 => SnmpValue::Counter32(decode_uint(payload)? as u32),
        TAG_GAUGE32 => SnmpValue::Gauge32(decode_uint(payload)? as u32),
        TAG_TIMETICKS => SnmpValue::TimeTicks(decode_uint(payload)? as u32),
        TAG_OPAQUE => SnmpValue::Opaque(payload.to_vec()),
        TAG_COUNTER64 => SnmpValue::Counter64(decode_uint(payload)?),
        TAG_NO_SUCH_OBJECT => SnmpValue::NoSuchObject,
        TAG_NO_SUCH_INSTANCE => SnmpValue::NoSuchInstance,
        TAG_END_OF_MIB => SnmpValue::EndOfMibView,
        _ => SnmpValue::Unknown {
            tag,
            data: payload.to_vec(),
        },
    })
}

fn encode_pdu(
    pdu_tag: u8,
    request_id: i32,
    error_status: i64,
    error_index: i64,
    oids: &[Vec<u32>],
) -> Vec<u8> {
    let varbinds: Vec<Vec<u8>> = oids
        .iter()
        .map(|oid| ber_seq(&[ber_oid(oid), ber_null()]))
        .collect();
    let mut body = Vec::new();
    body.extend_from_slice(&ber_int(request_id as i64));
    body.extend_from_slice(&ber_int(error_status));
    body.extend_from_slice(&ber_int(error_index));
    body.extend_from_slice(&ber_seq(&varbinds));
    ber_tlv(pdu_tag, &body)
}

fn decode_pdu_with_allowed(
    bytes: &[u8],
    allow_requests: bool,
) -> CoreResult<(u8, i32, i64, i64, Vec<SnmpVarBind>)> {
    let (pdu_tag, mut rest, _) = decode_tlv(bytes)?;
    let valid_response = pdu_tag == PDU_GET_RESPONSE || pdu_tag == PDU_REPORT;
    let valid_request = allow_requests
        && (pdu_tag == PDU_GET || pdu_tag == PDU_GET_NEXT || pdu_tag == PDU_GET_BULK);
    if !valid_response && !valid_request {
        return Err(CoreError::protocol(format!(
            "予期しない SNMP PDU タグです: 0x{pdu_tag:02x}"
        )));
    }
    let (t, req_b, r) = decode_tlv(rest)?;
    if t != TAG_INT {
        return Err(CoreError::protocol("PDU request-id が不正です"));
    }
    let request_id = decode_int(req_b)? as i32;
    rest = r;

    let (t, err_b, r) = decode_tlv(rest)?;
    if t != TAG_INT {
        return Err(CoreError::protocol("PDU error-status が不正です"));
    }
    let error_status = decode_int(err_b)?;
    rest = r;

    let (t, idx_b, r) = decode_tlv(rest)?;
    if t != TAG_INT {
        return Err(CoreError::protocol("PDU error-index が不正です"));
    }
    let error_index = decode_int(idx_b)?;
    rest = r;

    let (t, mut vb_list, _) = decode_tlv(rest)?;
    if t != TAG_SEQ {
        return Err(CoreError::protocol("PDU varbind list が不正です"));
    }
    let mut out = Vec::new();
    while !vb_list.is_empty() {
        let (t, vb, r) = decode_tlv(vb_list)?;
        if t != TAG_SEQ {
            return Err(CoreError::protocol("PDU varbind が不正です"));
        }
        vb_list = r;
        let (ot, ob, vr) = decode_tlv(vb)?;
        if ot != TAG_OID {
            return Err(CoreError::protocol("varbind OID が不正です"));
        }
        let oid = decode_oid(ob)?;
        let (vt, vbytes, _) = decode_tlv(vr)?;
        let value = decode_value(vt, vbytes)?;
        out.push(SnmpVarBind::from_parts(oid, value));
    }
    Ok((pdu_tag, request_id, error_status, error_index, out))
}

fn decode_pdu(bytes: &[u8]) -> CoreResult<(u8, i32, i64, i64, Vec<SnmpVarBind>)> {
    decode_pdu_with_allowed(bytes, false)
}

// ---------------------------------------------------------------------------
// SNMPv1 / v2c framing
// ---------------------------------------------------------------------------

fn encode_v1_v2c_message(version: SnmpVersion, community: &str, pdu: Vec<u8>) -> Vec<u8> {
    ber_seq(&[
        ber_int(version.wire_version()),
        ber_octet(community.as_bytes()),
        pdu,
    ])
}

fn decode_v1_v2c_message(packet: &[u8]) -> CoreResult<(i32, i64, i64, Vec<SnmpVarBind>)> {
    let (tag, body, _) = decode_tlv(packet)?;
    if tag != TAG_SEQ {
        return Err(CoreError::protocol("SNMP メッセージの SEQUENCE が不正です"));
    }
    let (_, _ver, rest) = decode_tlv(body)?;
    let (_, _comm, rest) = decode_tlv(rest)?;
    let (_pdu_tag, req_id, err_status, err_index, vbs) = decode_pdu(rest)?;
    Ok((req_id, err_status, err_index, vbs))
}

// ---------------------------------------------------------------------------
// SNMPv3 USM framing
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
struct V3EngineState {
    engine_id: Vec<u8>,
    engine_boots: i64,
    engine_time: i64,
    salt: u64,
}

fn encode_usm_params(
    state: &V3EngineState,
    username: &str,
    auth_params: &[u8],
    priv_params: &[u8],
) -> Vec<u8> {
    ber_seq(&[
        ber_octet(&state.engine_id),
        ber_int(state.engine_boots),
        ber_int(state.engine_time),
        ber_octet(username.as_bytes()),
        ber_octet(auth_params),
        ber_octet(priv_params),
    ])
}

fn decode_usm_params(bytes: &[u8]) -> CoreResult<(V3EngineState, Vec<u8>, Vec<u8>)> {
    let (t, mut rest, _) = decode_tlv(bytes)?;
    if t != TAG_SEQ {
        return Err(CoreError::protocol("USM parameters SEQUENCE が不正です"));
    }
    let (_, eng_id, r) = decode_tlv(rest)?;
    rest = r;
    let (_, boots, r) = decode_tlv(rest)?;
    rest = r;
    let (_, time, r) = decode_tlv(rest)?;
    rest = r;
    let (_, _user, r) = decode_tlv(rest)?;
    rest = r;
    let (_, auth_params, r) = decode_tlv(rest)?;
    rest = r;
    let (_, priv_params, _) = decode_tlv(rest)?;
    Ok((
        V3EngineState {
            engine_id: eng_id.to_vec(),
            engine_boots: decode_int(boots)?,
            engine_time: decode_int(time)?,
            salt: 0,
        },
        auth_params.to_vec(),
        priv_params.to_vec(),
    ))
}

fn aes128_iv(engine_boots: i64, engine_time: i64, salt: u64) -> ([u8; 16], [u8; 8]) {
    let mut iv = [0u8; 16];
    iv[0..4].copy_from_slice(&(engine_boots as u32).to_be_bytes());
    iv[4..8].copy_from_slice(&(engine_time as u32).to_be_bytes());
    let priv_params = salt.to_be_bytes();
    iv[8..16].copy_from_slice(&priv_params);
    (iv, priv_params)
}

fn build_v3_packet(
    target: &SnmpTarget,
    state: &mut V3EngineState,
    msg_id: i32,
    pdu: Vec<u8>,
    reportable: bool,
    discovery: bool,
) -> CoreResult<Vec<u8>> {
    let (flags, auth_len, use_auth, use_priv) = if discovery {
        (0x04u8, 0usize, false, false)
    } else {
        match target.v3_security_level {
            SnmpSecurityLevel::NoAuthNoPriv => {
                (if reportable { 0x04 } else { 0x00 }, 0, false, false)
            }
            SnmpSecurityLevel::AuthNoPriv => (
                (if reportable { 0x04 } else { 0x00 }) | 0x01,
                target.v3_auth_protocol.alg().mac_len(),
                true,
                false,
            ),
            SnmpSecurityLevel::AuthPriv => (
                (if reportable { 0x04 } else { 0x00 }) | 0x03,
                target.v3_auth_protocol.alg().mac_len(),
                true,
                true,
            ),
        }
    };

    let global_data = ber_seq(&[
        ber_int(msg_id as i64),
        ber_int(65_507),
        ber_octet(&[flags]),
        ber_int(3), // USM
    ]);

    let scoped_pdu = ber_seq(&[
        ber_octet(&state.engine_id),
        ber_octet(target.v3_context_name.as_bytes()),
        pdu,
    ]);

    let (msg_data, priv_params) = if use_priv {
        if target.v3_priv_protocol != SnmpPrivProtocol::Aes128 {
            return Err(CoreError::unsupported(
                "SNMPv3 暗号化は現在 AES128 のみネイティブ対応しています",
            ));
        }
        state.salt = state.salt.wrapping_add(1);
        let (iv, pp) = aes128_iv(state.engine_boots, state.engine_time, state.salt);
        let priv_key_full = target
            .v3_auth_protocol
            .alg()
            .localize_key(&target.v3_priv_passphrase, &state.engine_id);
        let mut key16 = [0u8; 16];
        key16.copy_from_slice(&priv_key_full[..16]);
        let encrypted = aes128_cfb_encrypt(&key16, &iv, &scoped_pdu);
        (ber_octet(&encrypted), pp.to_vec())
    } else {
        (scoped_pdu, Vec::new())
    };

    let username = if discovery {
        ""
    } else {
        target.v3_username.as_str()
    };
    let zero_mac = vec![0u8; auth_len];
    let usm_bytes = encode_usm_params(state, username, &zero_mac, &priv_params);
    let mut packet = ber_seq(&[ber_int(3), global_data, ber_octet(&usm_bytes), msg_data]);

    if use_auth {
        let auth_key = target
            .v3_auth_protocol
            .alg()
            .localize_key(&target.v3_auth_passphrase, &state.engine_id);
        let mac = target
            .v3_auth_protocol
            .alg()
            .hmac_truncated(&auth_key, &packet);
        if let Some(pos) = packet
            .windows(auth_len)
            .position(|w| w == zero_mac.as_slice())
        {
            packet[pos..pos + auth_len].copy_from_slice(&mac);
        } else {
            return Err(CoreError::protocol(
                "SNMPv3 認証パラメータの埋め込み位置が見つかりません",
            ));
        }
    }

    Ok(packet)
}

type DecodedV3Packet = (V3EngineState, u8, i32, i64, i64, Vec<SnmpVarBind>);

fn decode_v3_packet_inner(
    target: &SnmpTarget,
    packet: &[u8],
    allow_requests: bool,
) -> CoreResult<DecodedV3Packet> {
    let (tag, body, _) = decode_tlv(packet)?;
    if tag != TAG_SEQ {
        return Err(CoreError::protocol("SNMPv3 メッセージが不正です"));
    }
    let (_, _ver, rest) = decode_tlv(body)?;
    let (_, global, rest) = decode_tlv(rest)?;
    let (_, _, grest) = decode_tlv(global)?; // msgID
    let (_, _, grest) = decode_tlv(grest)?; // msgMaxSize
    let (_, flags_b, _) = decode_tlv(grest)?;
    let flags = flags_b.first().copied().unwrap_or(0);
    let is_priv = flags & 0x02 != 0;

    let (_, sec_params_bytes, rest) = decode_tlv(rest)?;
    let (state, _auth_params, priv_params) = decode_usm_params(sec_params_bytes)?;

    let scoped_bytes = if is_priv {
        if target.v3_priv_protocol != SnmpPrivProtocol::Aes128 {
            return Err(CoreError::protocol("SNMPv3 AES128 復号に失敗しました"));
        }
        let (vt, ciphertext, _) = decode_tlv(rest)?;
        if vt != TAG_OCTET {
            return Err(CoreError::protocol(
                "SNMPv3 暗号化データが OCTET STRING ではありません",
            ));
        }
        if priv_params.len() != 8 {
            return Err(CoreError::protocol("SNMPv3 AES privParams 長が不正です"));
        }
        let mut salt_b = [0u8; 8];
        salt_b.copy_from_slice(&priv_params);
        let (iv, _) = aes128_iv(
            state.engine_boots,
            state.engine_time,
            u64::from_be_bytes(salt_b),
        );
        let priv_key_full = target
            .v3_auth_protocol
            .alg()
            .localize_key(&target.v3_priv_passphrase, &state.engine_id);
        let mut key16 = [0u8; 16];
        key16.copy_from_slice(&priv_key_full[..16]);
        aes128_cfb_decrypt(&key16, &iv, ciphertext)
    } else {
        rest.to_vec()
    };

    let (st, sbody, _) = decode_tlv(&scoped_bytes)?;
    if st != TAG_SEQ {
        return Err(CoreError::protocol(
            "SNMPv3 scopedPDU SEQUENCE が不正です（鍵不一致の可能性）",
        ));
    }
    let (_, _ctx_engine, srest) = decode_tlv(sbody)?;
    let (_, _ctx_name, srest) = decode_tlv(srest)?;
    let (pdu_tag, req_id, err_status, err_index, vbs) =
        decode_pdu_with_allowed(srest, allow_requests)?;
    Ok((state, pdu_tag, req_id, err_status, err_index, vbs))
}

fn decode_v3_packet(target: &SnmpTarget, packet: &[u8]) -> CoreResult<DecodedV3Packet> {
    decode_v3_packet_inner(target, packet, false)
}

// ---------------------------------------------------------------------------
// UDP transport & Public API
// ---------------------------------------------------------------------------

pub fn resolve_addr(host: &str, port: u16) -> CoreResult<SocketAddr> {
    (host, port)
        .to_socket_addrs()
        .map_err(|e| {
            CoreError::protocol(format!(
                "SNMP ホスト解決に失敗しました ({host}:{port}): {e}"
            ))
        })?
        .next()
        .ok_or_else(|| {
            CoreError::protocol(format!(
                "SNMP ホストのアドレスが見つかりません: {host}:{port}"
            ))
        })
}

fn bind_for(remote: &SocketAddr) -> CoreResult<UdpSocket> {
    let local = if remote.is_ipv6() {
        "[::]:0"
    } else {
        "0.0.0.0:0"
    };
    UdpSocket::bind(local)
        .map_err(|e| CoreError::protocol(format!("SNMP UDP ソケット作成に失敗しました: {e}")))
}

fn send_and_recv(
    sock: &UdpSocket,
    remote: SocketAddr,
    payload: &[u8],
    timeout: Duration,
    retries: u8,
) -> CoreResult<Vec<u8>> {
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

fn discover_v3_engine_with_transport(
    transport: &dyn crate::port::SnmpTransportPort,
    remote: SocketAddr,
    target: &SnmpTarget,
) -> CoreResult<V3EngineState> {
    let mut state = V3EngineState::default();
    let pdu = encode_pdu(PDU_GET, 1, 0, 0, &[]);
    let packet = build_v3_packet(target, &mut state, 1, pdu, true, true)?;
    let resp = transport.exchange(remote, &packet, target.timeout, target.retries)?;
    let (discovered, _, _, _, _, _) = decode_v3_packet(target, &resp)?;
    if discovered.engine_id.is_empty() {
        return Err(CoreError::protocol("SNMPv3 engineID の取得に失敗しました"));
    }
    Ok(discovered)
}

struct SocketTransport<'a>(&'a UdpSocket);

impl crate::port::SnmpTransportPort for SocketTransport<'_> {
    fn exchange(
        &self,
        remote: SocketAddr,
        payload: &[u8],
        timeout: Duration,
        retries: u8,
    ) -> crate::error::CoreResult<Vec<u8>> {
        send_and_recv(self.0, remote, payload, timeout, retries)
    }
}

fn error_status_message(status: i64, index: i64) -> String {
    let name = match status {
        1 => "tooBig",
        2 => "noSuchName",
        3 => "badValue",
        4 => "readOnly",
        5 => "genErr",
        6 => "noAccess",
        16 => "authorizationError",
        _ => "snmpError",
    };
    format!("SNMP エラー応答: {name} (status={status}, index={index})")
}

#[allow(clippy::too_many_arguments)]
fn execute_pdu_with_transport(
    transport: &dyn crate::port::SnmpTransportPort,
    remote: SocketAddr,
    target: &SnmpTarget,
    v3_state: &mut Option<V3EngineState>,
    req_id: i32,
    pdu_tag: u8,
    err_status: i64,
    err_index: i64,
    oids: &[Vec<u32>],
) -> CoreResult<Vec<SnmpVarBind>> {
    let pdu = encode_pdu(pdu_tag, req_id, err_status, err_index, oids);
    match target.version {
        SnmpVersion::V1 | SnmpVersion::V2c => {
            let msg = encode_v1_v2c_message(target.version, &target.community, pdu);
            let resp = transport.exchange(remote, &msg, target.timeout, target.retries)?;
            let (_id, es, ei, vbs) = decode_v1_v2c_message(&resp)?;
            if es != 0 {
                return Err(CoreError::protocol(error_status_message(es, ei)));
            }
            Ok(vbs)
        }
        SnmpVersion::V3 => {
            if v3_state.is_none() {
                *v3_state = Some(discover_v3_engine_with_transport(
                    transport, remote, target,
                )?);
            }
            let st = v3_state.as_mut().unwrap();
            let msg = build_v3_packet(target, st, req_id, pdu, true, false)?;
            let resp = transport.exchange(remote, &msg, target.timeout, target.retries)?;
            let (new_st, rpdu_tag, _id, es, ei, vbs) = decode_v3_packet(target, &resp)?;
            st.engine_boots = new_st.engine_boots;
            st.engine_time = new_st.engine_time;
            if rpdu_tag == PDU_REPORT {
                let first_oid = vbs.first().map(|v| v.oid.as_str()).unwrap_or("unknown");
                return Err(CoreError::protocol(format!(
                    "SNMPv3 Report 応答を受信しました ({first_oid})"
                )));
            }
            if es != 0 {
                return Err(CoreError::protocol(error_status_message(es, ei)));
            }
            Ok(vbs)
        }
    }
}

/// Transport-injectable SNMP GET for unit testing and adapter-owned UDP sockets.
pub fn snmp_get_with(
    transport: &dyn crate::port::SnmpTransportPort,
    remote: SocketAddr,
    target: &SnmpTarget,
    oids: &[&str],
) -> CoreResult<Vec<SnmpVarBind>> {
    let parsed: Vec<Vec<u32>> = oids
        .iter()
        .map(|s| parse_oid(s))
        .collect::<CoreResult<_>>()?;
    let mut v3 = None;
    execute_pdu_with_transport(
        transport, remote, target, &mut v3, 1, PDU_GET, 0, 0, &parsed,
    )
}

pub fn snmp_get(target: &SnmpTarget, oids: &[&str]) -> CoreResult<Vec<SnmpVarBind>> {
    let remote = resolve_addr(&target.host, target.port)?;
    let sock = bind_for(&remote)?;
    snmp_get_with(&SocketTransport(&sock), remote, target, oids)
}

/// Transport-injectable SNMP GETNEXT for unit testing and adapter-owned UDP sockets.
pub fn snmp_get_next_with(
    transport: &dyn crate::port::SnmpTransportPort,
    remote: SocketAddr,
    target: &SnmpTarget,
    oids: &[&str],
) -> CoreResult<Vec<SnmpVarBind>> {
    let parsed: Vec<Vec<u32>> = oids
        .iter()
        .map(|s| parse_oid(s))
        .collect::<CoreResult<_>>()?;
    let mut v3 = None;
    execute_pdu_with_transport(
        transport,
        remote,
        target,
        &mut v3,
        1,
        PDU_GET_NEXT,
        0,
        0,
        &parsed,
    )
}

pub fn snmp_get_next(target: &SnmpTarget, oids: &[&str]) -> CoreResult<Vec<SnmpVarBind>> {
    let remote = resolve_addr(&target.host, target.port)?;
    let sock = bind_for(&remote)?;
    snmp_get_next_with(&SocketTransport(&sock), remote, target, oids)
}

/// Transport-injectable SNMP GETBULK for unit testing and adapter-owned UDP sockets.
pub fn snmp_get_bulk_with(
    transport: &dyn crate::port::SnmpTransportPort,
    remote: SocketAddr,
    target: &SnmpTarget,
    oids: &[&str],
    max_repetitions: u32,
) -> CoreResult<Vec<SnmpVarBind>> {
    if target.version == SnmpVersion::V1 {
        return Err(CoreError::unsupported(
            "SNMPv1 は GetBulk に対応していません",
        ));
    }
    let parsed: Vec<Vec<u32>> = oids
        .iter()
        .map(|s| parse_oid(s))
        .collect::<CoreResult<_>>()?;
    let mut v3 = None;
    execute_pdu_with_transport(
        transport,
        remote,
        target,
        &mut v3,
        1,
        PDU_GET_BULK,
        0,
        max_repetitions.max(1) as i64,
        &parsed,
    )
}

pub fn snmp_get_bulk(
    target: &SnmpTarget,
    oids: &[&str],
    max_repetitions: u32,
) -> CoreResult<Vec<SnmpVarBind>> {
    let remote = resolve_addr(&target.host, target.port)?;
    let sock = bind_for(&remote)?;
    snmp_get_bulk_with(&SocketTransport(&sock), remote, target, oids, max_repetitions)
}

/// Transport-injectable SNMP WALK for unit testing and adapter-owned UDP sockets.
pub fn snmp_walk_with(
    transport: &dyn crate::port::SnmpTransportPort,
    remote: SocketAddr,
    target: &SnmpTarget,
    root_oid: &str,
    max_varbinds: usize,
) -> CoreResult<Vec<SnmpVarBind>> {
    let root = parse_oid(root_oid)?;
    let mut v3 = None;
    let mut current = root.clone();
    let mut results = Vec::new();
    let mut req_id = 1i32;
    let mut use_bulk = target.version != SnmpVersion::V1;
    let limit = max_varbinds.max(1);

    while results.len() < limit {
        let pdu_tag = if use_bulk { PDU_GET_BULK } else { PDU_GET_NEXT };
        let max_rep = if use_bulk {
            (target.max_repetitions.max(1) as usize).min(limit - results.len()) as i64
        } else {
            0
        };
        let batch = match execute_pdu_with_transport(
            transport,
            remote,
            target,
            &mut v3,
            req_id,
            pdu_tag,
            0,
            max_rep,
            std::slice::from_ref(&current),
        ) {
            Ok(vbs) => vbs,
            Err(_) if use_bulk => {
                use_bulk = false;
                continue;
            }
            Err(e) if target.version == SnmpVersion::V1 && e.message.contains("noSuchName") => {
                break;
            }
            Err(e) => return Err(e),
        };
        req_id = req_id.wrapping_add(1);
        if batch.is_empty() {
            break;
        }
        let mut stop = false;
        for vb in batch {
            if matches!(vb.raw_value, Some(SnmpValue::EndOfMibView)) {
                stop = true;
                break;
            }
            if !oid_is_prefix(&root, &vb.oid_parts) {
                stop = true;
                break;
            }
            if vb.oid_parts <= current {
                stop = true;
                break;
            }
            current = vb.oid_parts.clone();
            results.push(vb);
            if results.len() >= limit {
                stop = true;
                break;
            }
        }
        if stop {
            break;
        }
    }
    Ok(results)
}

pub fn snmp_walk(
    target: &SnmpTarget,
    root_oid: &str,
    max_varbinds: usize,
) -> CoreResult<Vec<SnmpVarBind>> {
    let remote = resolve_addr(&target.host, target.port)?;
    let sock = bind_for(&remote)?;
    snmp_walk_with(
        &SocketTransport(&sock),
        remote,
        target,
        root_oid,
        max_varbinds,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn encode_response_vb(oid: &[u32], val: Vec<u8>) -> Vec<u8> {
        ber_seq(&[ber_oid(oid), val])
    }

    #[test]
    fn oid_and_ber_roundtrip() {
        let parsed = parse_oid(".1.3.6.1.2.1.1.1.0").unwrap();
        assert_eq!(parsed, vec![1, 3, 6, 1, 2, 1, 1, 1, 0]);
        let enc = ber_oid(&parsed);
        let (t, payload, _) = decode_tlv(&enc).unwrap();
        assert_eq!(t, TAG_OID);
        assert_eq!(decode_oid(payload).unwrap(), parsed);
        assert_eq!(format_oid(&parsed), "1.3.6.1.2.1.1.1.0");
    }

    #[test]
    fn mock_udp_v2c_get_and_walk() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let addr = server.local_addr().unwrap();
        let tree = [
            (
                vec![1, 3, 6, 1, 2, 1, 1, 1, 0],
                ber_octet(b"Mikomai Test Router"),
            ),
            (vec![1, 3, 6, 1, 2, 1, 1, 5, 0], ber_octet(b"core-rtr-01")),
            (vec![1, 3, 6, 1, 2, 1, 2, 1, 0], ber_int(4)),
        ];
        let handle = thread::spawn(move || {
            let mut buf = [0u8; 4096];
            for _ in 0..2 {
                let (n, peer) = server.recv_from(&mut buf).unwrap();
                let (_, body, _) = decode_tlv(&buf[..n]).unwrap();
                let (_, _, rest) = decode_tlv(body).unwrap();
                let (_, _, rest) = decode_tlv(rest).unwrap();
                let (pdu_tag, pdu_body, _) = decode_tlv(rest).unwrap();
                let (_, req_b, pr) = decode_tlv(pdu_body).unwrap();
                let req_id = decode_int(req_b).unwrap() as i32;
                let (_, _, pr) = decode_tlv(pr).unwrap();
                let (_, _, pr) = decode_tlv(pr).unwrap();
                let (_, vb_list, _) = decode_tlv(pr).unwrap();
                let (_, vb, _) = decode_tlv(vb_list).unwrap();
                let (_, ob, _) = decode_tlv(vb).unwrap();
                let req_oid = decode_oid(ob).unwrap();

                let mut resp_vbs = Vec::new();
                if pdu_tag == PDU_GET {
                    if let Some((o, v)) = tree.iter().find(|(o, _)| o == &req_oid) {
                        resp_vbs.push(encode_response_vb(o, v.clone()));
                    } else {
                        resp_vbs.push(encode_response_vb(&req_oid, vec![TAG_NO_SUCH_OBJECT, 0]));
                    }
                } else {
                    for (o, v) in tree.iter().filter(|(o, _)| o > &req_oid).take(5) {
                        resp_vbs.push(encode_response_vb(o, v.clone()));
                    }
                    if resp_vbs.is_empty() {
                        resp_vbs.push(encode_response_vb(&req_oid, vec![TAG_END_OF_MIB, 0]));
                    }
                }
                let mut pdu = Vec::new();
                pdu.extend_from_slice(&ber_int(req_id as i64));
                pdu.extend_from_slice(&ber_int(0));
                pdu.extend_from_slice(&ber_int(0));
                pdu.extend_from_slice(&ber_seq(&resp_vbs));
                let msg = encode_v1_v2c_message(
                    SnmpVersion::V2c,
                    "public",
                    ber_tlv(PDU_GET_RESPONSE, &pdu),
                );
                server.send_to(&msg, peer).unwrap();
            }
        });

        let target = SnmpTarget {
            host: "127.0.0.1".into(),
            port: addr.port(),
            version: SnmpVersion::V2c,
            community: "public".into(),
            timeout: Duration::from_secs(2),
            ..Default::default()
        };
        let got = snmp_get(&target, &["1.3.6.1.2.1.1.1.0"]).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].value, "Mikomai Test Router");

        let walked = snmp_walk(&target, "1.3.6.1.2.1.1", 50).unwrap();
        assert_eq!(walked.len(), 2);
        assert_eq!(walked[0].oid, "1.3.6.1.2.1.1.1.0");
        assert_eq!(walked[1].value, "core-rtr-01");
        handle.join().unwrap();
    }

    #[test]
    fn mock_udp_v3_auth_priv_get() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let addr = server.local_addr().unwrap();
        let engine_id = vec![0x80, 0x00, 0x1f, 0x88, 0x01, 0x02, 0x03, 0x04];
        let target = SnmpTarget {
            host: "127.0.0.1".into(),
            port: addr.port(),
            version: SnmpVersion::V3,
            v3_username: "mikomai".into(),
            v3_security_level: SnmpSecurityLevel::AuthPriv,
            v3_auth_protocol: SnmpAuthProtocol::Sha256,
            v3_auth_passphrase: "AuthPassword123!".into(),
            v3_priv_protocol: SnmpPrivProtocol::Aes128,
            v3_priv_passphrase: "PrivPassword123!".into(),
            timeout: Duration::from_secs(2),
            ..Default::default()
        };
        let st_clone = target.clone();
        let eid = engine_id.clone();
        let handle = thread::spawn(move || {
            let mut buf = [0u8; 4096];
            // 1. Discovery
            let (_, peer) = server.recv_from(&mut buf).unwrap();
            let mut st = V3EngineState {
                engine_id: eid.clone(),
                engine_boots: 7,
                engine_time: 1234,
                salt: 0,
            };
            let report = encode_pdu(
                PDU_REPORT,
                1,
                0,
                0,
                &[vec![1, 3, 6, 1, 6, 3, 15, 1, 1, 4, 0]],
            );
            let disc_resp = build_v3_packet(&st_clone, &mut st, 1, report, false, true).unwrap();
            server.send_to(&disc_resp, peer).unwrap();

            // 2. Authenticated + encrypted Get
            let (n, peer) = server.recv_from(&mut buf).unwrap();
            let (_in_st, _tag, req_id, _, _, vbs) =
                decode_v3_packet_inner(&st_clone, &buf[..n], true).unwrap();
            assert_eq!(vbs[0].oid, "1.3.6.1.2.1.1.5.0");
            let mut pdu = Vec::new();
            pdu.extend_from_slice(&ber_int(req_id as i64));
            pdu.extend_from_slice(&ber_int(0));
            pdu.extend_from_slice(&ber_int(0));
            pdu.extend_from_slice(&ber_seq(&[encode_response_vb(
                &[1, 3, 6, 1, 2, 1, 1, 5, 0],
                ber_octet(b"secure-rtr"),
            )]));
            let resp = build_v3_packet(
                &st_clone,
                &mut st,
                req_id,
                ber_tlv(PDU_GET_RESPONSE, &pdu),
                false,
                false,
            )
            .unwrap();
            server.send_to(&resp, peer).unwrap();
        });

        let got = snmp_get(&target, &["1.3.6.1.2.1.1.5.0"]).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].value, "secure-rtr");
        handle.join().unwrap();
    }
}
