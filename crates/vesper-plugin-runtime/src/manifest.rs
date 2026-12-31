use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use url::Url;
use vesper_core::SourceManifest;

use crate::RuntimeError;

/// A signed external Source Pack bundle containing one or more Source manifests (ADR 0012).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcePackIndex {
    pub pack_id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    /// Hex-encoded 32-byte Ed25519 public key of the pack publisher.
    pub public_key_hex: Option<String>,
    /// Hex-encoded 64-byte Ed25519 signature over `canonical_signing_payload()`.
    pub signature_hex: Option<String>,
    pub sources: Vec<SourceManifest>,
}

impl SourcePackIndex {
    /// Deterministic payload signed by the pack publisher (excludes `signature_hex` itself).
    pub fn canonical_signing_payload(&self) -> Result<Vec<u8>, RuntimeError> {
        #[derive(Serialize)]
        struct UnsignedPayload<'a> {
            pack_id: &'a str,
            name: &'a str,
            version: &'a str,
            author: &'a str,
            public_key_hex: Option<&'a str>,
            sources: &'a [SourceManifest],
        }
        let payload = UnsignedPayload {
            pack_id: &self.pack_id,
            name: &self.name,
            version: &self.version,
            author: &self.author,
            public_key_hex: self.public_key_hex.as_deref(),
            sources: &self.sources,
        };
        Ok(serde_json::to_vec(&payload)?)
    }

    /// Verifies the Ed25519 signature when `public_key_hex` and `signature_hex` are present.
    pub fn verify_signature(&self) -> Result<bool, RuntimeError> {
        let (Some(pub_hex), Some(sig_hex)) =
            (self.public_key_hex.as_deref(), self.signature_hex.as_deref())
        else {
            return Ok(false);
        };

        let pub_bytes = decode_hex(pub_hex)
            .ok_or_else(|| RuntimeError::InvalidSignature("invalid public key hex".into()))?;
        let sig_bytes = decode_hex(sig_hex)
            .ok_or_else(|| RuntimeError::InvalidSignature("invalid signature hex".into()))?;

        let pub_array: [u8; 32] = pub_bytes
            .try_into()
            .map_err(|_| RuntimeError::InvalidSignature("public key must be 32 bytes".into()))?;
        let sig_array: [u8; 64] = sig_bytes
            .try_into()
            .map_err(|_| RuntimeError::InvalidSignature("signature must be 64 bytes".into()))?;

        let verifying_key = VerifyingKey::from_bytes(&pub_array)
            .map_err(|e| RuntimeError::InvalidSignature(e.to_string()))?;
        let signature = Signature::from_bytes(&sig_array);
        let payload = self.canonical_signing_payload()?;

        verifying_key
            .verify(&payload, &signature)
            .map(|()| true)
            .map_err(|_| RuntimeError::InvalidSignature("Ed25519 signature mismatch".into()))
    }
}

/// Validates that `raw_url` uses `http`/`https`, is NOT a loopback/private address, and matches
/// one of the plugin's declared `allowed_domains` (exact host or subdomain match).
pub fn check_url_allowed(raw_url: &str, allowed_domains: &[String]) -> Result<Url, RuntimeError> {
    let parsed = Url::parse(raw_url)
        .map_err(|err| RuntimeError::DisallowedUrl(format!("invalid URL '{raw_url}': {err}")))?;

    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(RuntimeError::DisallowedUrl(format!(
            "scheme '{}' is not permitted",
            parsed.scheme()
        )));
    }

    let Some(host) = parsed.host_str() else {
        return Err(RuntimeError::DisallowedUrl("URL has no host".into()));
    };
    let host_lower = host.trim_end_matches('.').to_ascii_lowercase();

    if is_private_or_loopback_host(&host_lower) {
        return Err(RuntimeError::DisallowedUrl(format!(
            "loopback or private host '{host_lower}' is blocked inside plugin sandbox"
        )));
    }

    let permitted = allowed_domains.iter().any(|domain| {
        let d = domain.trim().trim_end_matches('.').to_ascii_lowercase();
        !d.is_empty() && (host_lower == d || host_lower.ends_with(&format!(".{d}")))
    });

    if !permitted {
        return Err(RuntimeError::DisallowedUrl(format!(
            "host '{host_lower}' is not in plugin allowed_domains"
        )));
    }

    Ok(parsed)
}

fn is_private_or_loopback_host(host: &str) -> bool {
    if host == "localhost" || host.ends_with(".localhost") || host == "0.0.0.0" {
        return true;
    }
    let clean = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = clean.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
            }
            std::net::IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
        };
    }
    false
}

pub fn decode_hex(input: &str) -> Option<Vec<u8>> {
    let clean = input.trim();
    if !clean.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 2);
    for i in (0..clean.len()).step_by(2) {
        let byte = u8::from_str_radix(&clean[i..i + 2], 16).ok()?;
        out.push(byte);
    }
    Some(out)
}

pub fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
