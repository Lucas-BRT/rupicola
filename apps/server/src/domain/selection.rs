//! Selection domain rules: validating a selection's label, anchors and time spans.

use crate::domain::ApiError;
use rupicola_api::{MAX_SELECTION_ITEMS, MAX_SELECTION_LABEL_CHARS, NewSelection};

/// Checks a new selection before it is stored.
///
/// # Errors
///
/// [`ApiError::Invalid`] when the label is empty or too long, the anchor count is out of
/// range, or a fragment's time span ends before it starts.
pub fn validate(form: &NewSelection) -> Result<&str, ApiError> {
    let label = form.label.trim();
    if !(1..=MAX_SELECTION_LABEL_CHARS).contains(&label.chars().count()) {
        return Err(ApiError::invalid(format!(
            "a selection needs a label of at most {MAX_SELECTION_LABEL_CHARS} characters"
        )));
    }
    if !(1..=MAX_SELECTION_ITEMS).contains(&form.items.len()) {
        return Err(ApiError::invalid(format!(
            "a selection holds 1 to {MAX_SELECTION_ITEMS} anchors"
        )));
    }
    let backwards = form
        .items
        .iter()
        .filter_map(|item| item.fragment.as_ref()?.time_ms)
        .any(|[start, end]| start > end);
    if backwards {
        return Err(ApiError::invalid(
            "a fragment's time span cannot end before it starts",
        ));
    }
    Ok(label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rupicola_api::{CaptureId, Fragment, SelectionItem, SelectionMark};

    fn spanning(time_ms: [u64; 2]) -> NewSelection {
        NewSelection {
            label: "clip".to_owned(),
            items: vec![SelectionItem {
                capture: CaptureId::parse("cap").unwrap(),
                artifact: None,
                path: None,
                mark: SelectionMark::Proof,
                fragment: Some(Fragment {
                    time_ms: Some(time_ms),
                    rect: None,
                }),
            }],
        }
    }

    #[test]
    fn a_fragment_cannot_end_before_it_starts() {
        assert!(validate(&spanning([200, 800])).is_ok());
        assert!(validate(&spanning([500, 500])).is_ok(), "a single instant");
        assert!(matches!(
            validate(&spanning([800, 200])),
            Err(ApiError::Invalid(_))
        ));
    }
}
