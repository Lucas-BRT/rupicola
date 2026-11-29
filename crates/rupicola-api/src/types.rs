//! Strongly typed wrappers shared by the backend and its clients.

use crate::{JsonSchema, NewType};
use serde::Serialize;
use sha2::Digest;

/// A value that does not satisfy the invariant of the type being built from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct InvalidValue(pub &'static str);

/// Longest project id.
pub const MAX_PROJECT_ID_LEN: usize = 100;
const SHA256_HEX_LEN: usize = 64;

fn project_id(id: &str) -> Result<(), &'static str> {
    let slug = id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    if slug && (1..=MAX_PROJECT_ID_LEN).contains(&id.len()) {
        Ok(())
    } else {
        Err("the project id must have 1–100 letters, digits, - or _")
    }
}

fn sha256_hex(text: &str) -> Result<(), &'static str> {
    let lower_hex = text
        .bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if lower_hex && text.len() == SHA256_HEX_LEN {
        Ok(())
    } else {
        Err("a SHA-256 digest is 64 lowercase hex characters")
    }
}

/// A project's stable slug, chosen by the client; also a safe path segment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema, NewType)]
#[serde(transparent)]
#[newtype(validate = project_id)]
pub struct ProjectId(String);

/// A lowercase hex SHA-256 digest; safe as a file name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema, NewType)]
#[serde(transparent)]
#[newtype(validate = sha256_hex)]
pub struct Sha256Hex(String);

impl Sha256Hex {
    /// The digest of `data`.
    #[must_use]
    pub fn of(data: &[u8]) -> Self {
        Self(format!("{:x}", sha2::Sha256::digest(data)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_ids_are_checked_when_deserialized() {
        assert!(serde_json::from_str::<ProjectId>(r#""my-app_1""#).is_ok());
        for bad in [r#""""#, r#""a/b""#, r#"".." "#] {
            assert!(serde_json::from_str::<ProjectId>(bad).is_err());
        }
        assert!(ProjectId::parse("a".repeat(MAX_PROJECT_ID_LEN + 1)).is_err());
    }

    #[test]
    fn digests_are_lowercase_hex_and_serialize_transparently() {
        let digest = "ab".repeat(SHA256_HEX_LEN / 2);
        let parsed = Sha256Hex::parse(&digest).unwrap();
        assert_eq!(serde_json::to_value(&parsed).unwrap(), digest.as_str());
        assert!(Sha256Hex::parse(digest.to_uppercase()).is_err());
        assert!(Sha256Hex::parse("ab").is_err());
    }
}
