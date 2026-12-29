use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{DerSignature, VerifyingKey};

pub struct NonceStore {
    retention: Duration,
    max_entries: usize,
    seen: Mutex<HashMap<String, Instant>>,
}

impl NonceStore {
    pub fn new(window_secs: u64, max_entries: usize) -> Self {
        Self {
            retention: Duration::from_secs(window_secs.saturating_mul(2)),
            max_entries,
            seen: Mutex::new(HashMap::new()),
        }
    }

    pub fn record_if_new(&self, nonce: &str) -> Result<bool, &'static str> {
        let mut map = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        map.retain(|_, seen_at| now.saturating_duration_since(*seen_at) <= self.retention);

        if map.contains_key(nonce) {
            return Ok(false);
        }
        if map.len() >= self.max_entries {
            return Err("nonce cache full");
        }
        map.insert(nonce.to_string(), now);
        Ok(true)
    }
}

pub fn is_timestamp_valid(timestamp: u64, window_secs: u64) -> bool {
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
    };
    now.as_secs().abs_diff(timestamp) <= window_secs
}

pub fn verify_signature(
    keys: &[VerifyingKey],
    timestamp: u64,
    nonce: &str,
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
    let payload = format!("{timestamp}:{nonce}:{target}");
    keys.iter()
        .any(|key| key.verify(payload.as_bytes(), &signature).is_ok())
}
