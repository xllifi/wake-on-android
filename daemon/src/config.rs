use std::collections::HashMap;
use std::fs;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use p256::ecdsa::VerifyingKey;
use p256::pkcs8::DecodePublicKey;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct RawConfig {
    #[serde(default = "default_bind")]
    bind: String,
    #[serde(default)]
    bind_interface: Option<String>,
    #[serde(default)]
    wol_bind: Option<String>,
    #[serde(default = "default_challenge_ttl_secs")]
    challenge_ttl_secs: u64,
    #[serde(default = "default_max_pending_challenges")]
    max_pending_challenges: usize,
    #[serde(default)]
    authorized_keys: Vec<String>,
    #[serde(default)]
    targets: HashMap<String, RawTarget>,
}

#[derive(Debug, Deserialize)]
struct RawTarget {
    mac: String,
    #[serde(default = "default_broadcast")]
    broadcast: String,
    #[serde(default = "default_port")]
    port: u16,
}

fn default_bind() -> String {
    "0.0.0.0:8080".to_string()
}

fn default_challenge_ttl_secs() -> u64 {
    30
}

fn default_max_pending_challenges() -> usize {
    1024
}

fn default_broadcast() -> String {
    "255.255.255.255".to_string()
}

fn default_port() -> u16 {
    9
}

#[derive(Debug, Clone)]
pub struct Target {
    pub mac: [u8; 6],
    pub dest: SocketAddr,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind: SocketAddr,
    pub bind_interface: Option<String>,
    pub wol_bind: Option<IpAddr>,
    pub challenge_ttl_secs: u64,
    pub max_pending_challenges: usize,
    pub authorized_keys: Vec<VerifyingKey>,
    pub targets: HashMap<String, Target>,
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("failed to read config {}: {e}", path.display()))?;
        let raw: RawConfig = toml::from_str(&content)
            .map_err(|e| format!("failed to parse config {}: {e}", path.display()))?;

        let bind: SocketAddr = raw
            .bind
            .parse()
            .map_err(|e| format!("invalid bind address '{}': {e}", raw.bind))?;

        let bind_interface = raw
            .bind_interface
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let wol_bind = match raw.wol_bind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(ip_str) => Some(
                ip_str
                    .parse::<IpAddr>()
                    .map_err(|e| format!("invalid wol_bind IP '{ip_str}': {e}"))?,
            ),
            None => None,
        };

        let mut authorized_keys = Vec::with_capacity(raw.authorized_keys.len());
        for (idx, key_str) in raw.authorized_keys.iter().enumerate() {
            let key = parse_public_key(key_str)
                .map_err(|e| format!("invalid authorized_keys[{idx}]: {e}"))?;
            authorized_keys.push(key);
        }

        let mut targets = HashMap::with_capacity(raw.targets.len());
        for (name, raw_target) in raw.targets {
            let mac = parse_mac(&raw_target.mac)
                .map_err(|e| format!("invalid MAC for target '{name}': {e}"))?;
            let ip: IpAddr = raw_target
                .broadcast
                .parse()
                .map_err(|e| format!("invalid broadcast IP for target '{name}': {e}"))?;
            targets.insert(
                name,
                Target {
                    mac,
                    dest: SocketAddr::new(ip, raw_target.port),
                },
            );
        }

        Ok(Self {
            bind,
            bind_interface,
            wol_bind,
            challenge_ttl_secs: raw.challenge_ttl_secs.max(1),
            max_pending_challenges: raw.max_pending_challenges.max(1),
            authorized_keys,
            targets,
        })
    }
}

fn parse_public_key(input: &str) -> Result<VerifyingKey, String> {
    let trimmed = input.trim();
    if trimmed.contains("BEGIN PUBLIC KEY") {
        return VerifyingKey::from_public_key_pem(trimmed).map_err(|e| e.to_string());
    }
    let cleaned: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    let der = BASE64_STANDARD
        .decode(cleaned)
        .map_err(|e| format!("base64 decode error: {e}"))?;
    VerifyingKey::from_public_key_der(&der).map_err(|e| e.to_string())
}

fn parse_mac(input: &str) -> Result<[u8; 6], String> {
    let hex: String = input
        .chars()
        .filter(|c| !matches!(c, ':' | '-' | '.' | ' '))
        .collect();
    if hex.len() != 12 {
        return Err(format!("expected 12 hex characters, got {}", hex.len()));
    }
    let mut mac = [0u8; 6];
    for (i, slot) in mac.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
            .map_err(|e| format!("invalid hex byte: {e}"))?;
    }
    Ok(mac)
}
