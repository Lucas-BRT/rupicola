//! Strongly typed wrappers shared by the backend and its clients.

/// A value that does not satisfy the invariant of the type being built from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct InvalidValue(pub &'static str);
