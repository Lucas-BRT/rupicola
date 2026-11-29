//! Secrets, their digests, and the clock every record is stamped with.

use argon2::password_hash::rand_core::{OsRng, RngCore};
use rupicola_api::TimestampMs;
use rupicola_api::{InviteCode, SecretToken};

/// Random bytes in every secret (sessions, tokens, invitation codes).
const SECRET_BYTES: usize = 32;
/// Length of a secret or SHA-256 digest written as hex.
pub const HEX_SECRET_LEN: usize = 64;

/// Current time in Unix milliseconds.
pub fn now_ms() -> TimestampMs {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    TimestampMs::new(i64::try_from(millis).unwrap_or(i64::MAX))
}

/// A new 256-bit secret, hex encoded.
fn random_hex() -> String {
    let mut bytes = [0u8; SECRET_BYTES];
    OsRng.fill_bytes(&mut bytes);
    bytes
        .iter()
        .fold(String::with_capacity(HEX_SECRET_LEN), |mut hex, byte| {
            use std::fmt::Write;
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// A new bearer secret.
pub fn token() -> SecretToken {
    SecretToken::from(random_hex())
}

/// A new invitation code.
pub fn invite_code() -> InviteCode {
    InviteCode::from(random_hex())
}

/// Whether `secret` has the shape of one this server issues.
pub fn well_formed(secret: &SecretToken) -> bool {
    let text = secret.as_str();
    text.len() == HEX_SECRET_LEN && text.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_hex() {
        let (first, second) = (token(), token());
        assert!(well_formed(&first));
        assert_ne!(first, second);
        assert_ne!(invite_code().as_str(), first.as_str());
    }
}
