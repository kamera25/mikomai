//! Audited RustCrypto primitives for SNMPv3 USM (RFC 3414, RFC 3826, RFC 7860).
//!
//! Replaces the previous inline MD5/SHA-1/HMAC/AES implementations with
//! RustCrypto crates (`md-5`, `sha1`, `sha2`, `hmac`, `aes`).

use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use aes::Aes128;
use hmac::{Hmac, Mac};
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthAlg {
    Md5,
    Sha1,
    Sha256,
}

impl AuthAlg {
    pub fn digest_len(self) -> usize {
        match self {
            Self::Md5 => 16,
            Self::Sha1 => 20,
            Self::Sha256 => 32,
        }
    }

    /// RFC 3414 / RFC 7860 truncated authentication parameter length.
    pub fn mac_len(self) -> usize {
        match self {
            Self::Md5 | Self::Sha1 => 12,
            Self::Sha256 => 24,
        }
    }

    pub fn hash(self, data: &[u8]) -> Vec<u8> {
        match self {
            Self::Md5 => md5_digest(data).to_vec(),
            Self::Sha1 => sha1_digest(data).to_vec(),
            Self::Sha256 => Sha256::digest(data).to_vec(),
        }
    }

    /// Password-to-key + engineID localization per RFC 3414 Section 2.6 / RFC 7860.
    pub fn localize_key(self, password: &str, engine_id: &[u8]) -> Vec<u8> {
        let pw = password.as_bytes();
        if pw.is_empty() {
            return vec![0u8; self.digest_len()];
        }
        let ku = match self {
            Self::Md5 => expand_password::<Md5>(pw),
            Self::Sha1 => expand_password::<Sha1>(pw),
            Self::Sha256 => expand_password::<Sha256>(pw),
        };
        let mut loc = Vec::with_capacity(ku.len() * 2 + engine_id.len());
        loc.extend_from_slice(&ku);
        loc.extend_from_slice(engine_id);
        loc.extend_from_slice(&ku);
        self.hash(&loc)
    }

    /// Compute RFC 2104 HMAC and truncate to `mac_len()`.
    pub fn hmac_truncated(self, key: &[u8], msg: &[u8]) -> Vec<u8> {
        let mut full = match self {
            Self::Md5 => {
                let mut mac = <Hmac<Md5> as Mac>::new_from_slice(key).expect("HMAC key");
                mac.update(msg);
                mac.finalize().into_bytes().to_vec()
            }
            Self::Sha1 => {
                let mut mac = <Hmac<Sha1> as Mac>::new_from_slice(key).expect("HMAC key");
                mac.update(msg);
                mac.finalize().into_bytes().to_vec()
            }
            Self::Sha256 => {
                let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC key");
                mac.update(msg);
                mac.finalize().into_bytes().to_vec()
            }
        };
        full.truncate(self.mac_len());
        full
    }
}

fn expand_password<D: Digest>(pw: &[u8]) -> Vec<u8> {
    const TARGET: usize = 1_048_576;
    let mut hasher = D::new();
    let mut buf = [0u8; 64];
    let mut count = 0usize;
    while count < TARGET {
        for (i, slot) in buf.iter_mut().enumerate() {
            *slot = pw[(count + i) % pw.len()];
        }
        hasher.update(buf);
        count += 64;
    }
    hasher.finalize().to_vec()
}

/// AES-128-CFB128 encryption (RFC 3826) built on RustCrypto `aes::Aes128`.
pub fn aes128_cfb_encrypt(key: &[u8; 16], iv: &[u8; 16], plaintext: &[u8]) -> Vec<u8> {
    let cipher = Aes128::new(GenericArray::from_slice(key));
    let mut feedback = *iv;
    let mut out = Vec::with_capacity(plaintext.len());
    for chunk in plaintext.chunks(16) {
        let mut block = GenericArray::from(feedback);
        cipher.encrypt_block(&mut block);
        let mut next = [0u8; 16];
        for (i, &byte) in chunk.iter().enumerate() {
            let c = byte ^ block[i];
            out.push(c);
            next[i] = c;
        }
        feedback = next;
    }
    out
}

/// AES-128-CFB128 decryption (RFC 3826) built on RustCrypto `aes::Aes128`.
pub fn aes128_cfb_decrypt(key: &[u8; 16], iv: &[u8; 16], ciphertext: &[u8]) -> Vec<u8> {
    let cipher = Aes128::new(GenericArray::from_slice(key));
    let mut feedback = *iv;
    let mut out = Vec::with_capacity(ciphertext.len());
    for chunk in ciphertext.chunks(16) {
        let mut block = GenericArray::from(feedback);
        cipher.encrypt_block(&mut block);
        let mut next = [0u8; 16];
        for (i, &byte) in chunk.iter().enumerate() {
            out.push(byte ^ block[i]);
            next[i] = byte;
        }
        feedback = next;
    }
    out
}

pub fn sha1_digest(data: &[u8]) -> [u8; 20] {
    Sha1::digest(data).into()
}

pub fn md5_digest(data: &[u8]) -> [u8; 16] {
    Md5::digest(data).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_md5_and_aes128_cfb_vectors() {
        assert_eq!(
            hex(&md5_digest(b"abc")),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            hex(&sha1_digest(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        let key = [0x2b; 16];
        let iv = [0x01; 16];
        let plain = b"mikomai snmpv3 aes-128-cfb roundtrip test payload!";
        let cipher = aes128_cfb_encrypt(&key, &iv, plain);
        assert_ne!(&cipher[..], &plain[..]);
        let decrypted = aes128_cfb_decrypt(&key, &iv, &cipher);
        assert_eq!(&decrypted[..], &plain[..]);
    }

    #[test]
    fn hmac_truncates_to_rfc_lengths() {
        assert_eq!(AuthAlg::Md5.hmac_truncated(b"key", b"msg").len(), 12);
        assert_eq!(AuthAlg::Sha1.hmac_truncated(b"key", b"msg").len(), 12);
        assert_eq!(AuthAlg::Sha256.hmac_truncated(b"key", b"msg").len(), 24);
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
}
