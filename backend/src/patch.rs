//! The shared PATCH-merge helpers: absent fields keep the existing value.

/// For nullable numbers: `None` keeps `existing`, `Some(None)` clears it.
#[expect(
    clippy::option_option,
    reason = "the outer Option is PATCH field presence; the inner is the nullable value"
)]
pub(crate) fn merge_num(patch: Option<Option<f64>>, existing: Option<f64>) -> Option<f64> {
    patch.unwrap_or(existing)
}

/// For nullable text: `None` keeps `existing`; a present value is trimmed and
/// `null`/blank clears it.
#[expect(
    clippy::option_option,
    reason = "the outer Option is PATCH field presence; the inner is the nullable value"
)]
pub(crate) fn merge_text(
    patch: Option<Option<String>>,
    existing: Option<String>,
) -> Option<String> {
    patch.map_or(existing, |value| {
        value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
    })
}
