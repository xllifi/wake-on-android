use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD};
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{DerSignature, VerifyingKey};
use rand::RngCore;
use rand::rngs::OsRng;

pub struct ChallengeStore {
    ttl: Duration,
    max_pending: usize,
    entries: Mutex<HashMap<String, Instant>>,
}

impl ChallengeStore {
    pub fn new(ttl: Duration, max_pending: usize) -> Self {
        Self {
            ttl,
            max_pending,
            entries: Mutex::new(HashMap::new()),
        }
    }

    pub fn issue(&self) -> Result<String, &'static str> {
        let mut map = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        map.retain(|_, issued| now.saturating_duration_since(*issued) <= self.ttl);

        if map.len() >= self.max_pending {
            return Err("too many pending challenges");
        }

        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        let nonce = URL_SAFE_NO_PAD.encode(bytes);
        map.insert(nonce.clone(), now);
        Ok(nonce)
    }

    pub fn consume(&self, nonce: &str) -> bool {
        let mut map = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        match map.remove(nonce) {
            Some(issued) => issued.elapsed() <= self.ttl,
            None => false,
        }
    }
}

pub fn verify_signature(
    keys: &[VerifyingKey],
    challenge: &str,
    target: &str,
    signature_b64: &str,
) -> bool {
    let cleaned: String = signature_b64
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let Ok(sig_bytes) = BASE64_STANDARD.decode(cleaned) else {
        return false;
    };
    let Ok(signature) = DerSignature::from_bytes(&sig_bytes) else {
        return false;
    };
    let payload = format!("{challenge}:{target}");
    keys.iter()
        .any(|key| key.verify(payload.as_bytes(), &signature).is_ok())
}
