//! Strongly typed wrappers shared by the backend and its clients.

use crate::{JsonSchema, NewType};
use serde::{Deserialize, Serialize};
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

/// A bearer secret, shown once. The server keeps only its [`TokenDigest`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, NewType)]
#[serde(transparent)]
#[newtype(redact)]
pub struct SecretToken(String);

/// An invitation code, shown once. Any text is accepted, so that a wrong code reaches the
/// server and counts against the sign-up lockout.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, NewType)]
#[serde(transparent)]
#[newtype(redact)]
pub struct InviteCode(String);

/// The SHA-256 of a secret: what the server stores and compares.
#[derive(Clone, PartialEq, Eq, Serialize, JsonSchema, NewType)]
#[serde(transparent)]
#[newtype(validate = sha256_hex, redact, sql)]
pub struct TokenDigest(String);

impl TokenDigest {
    /// The digest of `secret`.
    #[must_use]
    pub fn of(secret: &str) -> Self {
        Self(Sha256Hex::of(secret.as_bytes()).into_inner())
    }

    /// The public name of the credential or invitation this digest belongs to.
    #[must_use]
    pub fn credential_id(&self) -> CredentialId {
        CredentialId(self.0.clone())
    }
}

/// Names a stored credential or invitation, to list and revoke it. It is the secret's
/// digest, so it does not reveal the secret.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema, NewType)]
#[serde(transparent)]
#[newtype(validate = sha256_hex)]
pub struct CredentialId(String);

fn entity_id(id: &str) -> Result<(), &'static str> {
    if id.is_empty() {
        Err("an id cannot be empty")
    } else {
        Ok(())
    }
}

/// An id the server or a publishing client gave to one stored record. Only emptiness is
/// refused, so every id already stored stays readable.
macro_rules! entity_ids {
    ($($(#[$doc:meta])+ $name:ident),+ $(,)?) => {$(
        $(#[$doc])+
        #[derive(
            Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema, NewType,
        )]
        #[serde(transparent)]
        #[newtype(validate = entity_id)]
        pub struct $name(String);
    )+};
}

entity_ids! {
    /// Names a capture.
    CaptureId,
    /// Names a stored media file of a capture.
    ArtifactId,
    /// Names a review finding.
    FindingId,
    /// Names a frozen selection.
    SelectionId,
    /// Names a filed problem.
    ProblemId,
    /// Names a fix.
    FixId,
    /// Names a comment on a problem.
    CommentId,
    /// Names an audit trail event.
    AuditEventId,
}

/// A person's user name, as stored and shown. Any text is accepted, so that a sign-in with a
/// malformed name reaches the server and counts against its lockout.
#[derive(
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    NewType,
)]
#[serde(transparent)]
pub struct Handle(String);

/// A moment as Unix milliseconds.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
    NewType,
)]
#[serde(transparent)]
#[newtype(numeric)]
pub struct TimestampMs(i64);

impl TimestampMs {
    /// The moment `millis` after this one; negative goes back. Saturates at the limits.
    #[must_use]
    pub const fn after_ms(self, millis: i64) -> Self {
        Self(self.0.saturating_add(millis))
    }

    /// Milliseconds from `earlier` to this moment; negative if `earlier` is later.
    #[must_use]
    pub const fn ms_since(self, earlier: Self) -> i64 {
        self.0.saturating_sub(earlier.0)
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
    fn secrets_never_show_in_debug_output() {
        let text = "hunter2";
        for shown in [
            format!("{:?}", SecretToken::from(text)),
            format!("{:?}", InviteCode::from(text)),
            format!("{:?}", TokenDigest::of(text)),
        ] {
            assert!(shown.contains("[redacted]"), "{shown}");
            assert!(!shown.contains(text), "{shown}");
        }
    }

    #[test]
    fn moments_are_plain_numbers_on_the_wire_and_never_overflow() {
        let now = TimestampMs::new(1_000);
        assert_eq!(serde_json::to_value(now).unwrap(), 1_000);
        assert_eq!(now.after_ms(500).ms_since(now), 500);
        assert_eq!(TimestampMs::new(i64::MAX).after_ms(1).get(), i64::MAX);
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
