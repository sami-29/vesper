use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::sync::Mutex;

/// Generates a 256-bit cryptographically random hex token from the operating system.
pub fn generate_secret_token() -> Option<String> {
    let mut bytes = [0u8; 32];
    if !os_random(&mut bytes) {
        return None;
    }
    Some(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Short-lived pairing challenge for 1-click LAN/PWA Companion QR pairing (ADR 0011).
#[derive(Debug, Clone)]
pub struct PairingChallenge {
    pub code: String,
    pub expires_at: DateTime<Utc>,
}

/// Manages single-use, 60-second Companion pairing codes in memory.
pub struct PairingBroker {
    challenges: Mutex<HashMap<String, DateTime<Utc>>>,
    ttl: Duration,
}

impl Default for PairingBroker {
    fn default() -> Self {
        Self::new(Duration::seconds(60))
    }
}

impl PairingBroker {
    pub fn new(ttl: Duration) -> Self {
        Self {
            challenges: Mutex::new(HashMap::new()),
            ttl,
        }
    }

    /// Issues a single-use pairing code valid for `ttl`.
    pub fn issue(&self) -> Option<PairingChallenge> {
        let code = generate_secret_token()?;
        let now = Utc::now();
        let expires_at = now + self.ttl;
        let mut guard = self.challenges.lock().unwrap();
        guard.retain(|_, exp| *exp > now);
        guard.insert(code.clone(), expires_at);
        Some(PairingChallenge { code, expires_at })
    }

    /// Consumes a pairing code if it exists and has not expired.
    pub fn consume(&self, code: &str) -> bool {
        let now = Utc::now();
        let mut guard = self.challenges.lock().unwrap();
        guard.retain(|_, exp| *exp > now);
        guard.remove(code).is_some()
    }
}

#[cfg(unix)]
fn os_random(bytes: &mut [u8]) -> bool {
    use std::io::Read;
    match std::fs::File::open("/dev/urandom") {
        Ok(mut source) => source.read_exact(bytes).is_ok(),
        Err(_) => false,
    }
}

#[cfg(windows)]
fn os_random(bytes: &mut [u8]) -> bool {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn SystemFunction036(buffer: *mut u8, length: u32) -> u8;
    }
    let Ok(length) = u32::try_from(bytes.len()) else {
        return false;
    };
    if length == 0 {
        return false;
    }
    // SAFETY: `bytes` is valid for `length` writable bytes for the duration of the call.
    unsafe { SystemFunction036(bytes.as_mut_ptr(), length) != 0 }
}

#[cfg(not(any(unix, windows)))]
fn os_random(_bytes: &mut [u8]) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_code_is_single_use_and_respects_expiry() {
        let broker = PairingBroker::default();
        let challenge = broker.issue().expect("OS randomness available");
        assert!(broker.consume(&challenge.code));
        assert!(!broker.consume(&challenge.code));

        let expired_broker = PairingBroker::new(Duration::seconds(-1));
        let expired = expired_broker.issue().expect("OS randomness available");
        assert!(!expired_broker.consume(&expired.code));
    }
}
