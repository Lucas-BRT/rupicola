//! What a project label must look like.

use super::ApiError;

const MAX_LABEL_CHARS: usize = 100;

pub fn clean_label(label: &str) -> Result<String, ApiError> {
    let label = label.trim();
    if (1..=MAX_LABEL_CHARS).contains(&label.chars().count()) {
        Ok(label.to_owned())
    } else {
        Err(ApiError::invalid(format!(
            "the project label must have 1–{MAX_LABEL_CHARS} characters"
        )))
    }
}
