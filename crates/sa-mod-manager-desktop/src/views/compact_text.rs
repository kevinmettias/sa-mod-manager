//! Dense text for packed panels: inline label/value stats and ellipsis-clipped cells.

use eframe::egui;

/// A dense inline stat (`label value`) with a trailing separator, for packing
/// many counts onto one wrapping line instead of a wall of boxed tiles.
pub(super) fn stat_inline(ui: &mut egui::Ui, label: &str, value: impl std::fmt::Display)
{
    ui.label(label);
    ui.strong(value.to_string());
    ui.separator();
}

/// A reason as a sentence of its own: with a capital first and one stop at the end.
pub(super) fn as_sentence(reason: &str) -> String
{
    let mut letters = reason.trim_end_matches('.').chars();
    let first: String = letters.next().map(|letter| return letter.to_uppercase().collect()).unwrap_or_default();
    return format!("{first}{}.", letters.as_str());
}

/// Shorten `text` to at most `max` characters with an ellipsis, so long free-text
/// cells cannot blow out a grid's width (full text stays available on hover).
pub(super) fn clip_text(text: &str, max: usize) -> String
{
    return if text.chars().count() > max
    {
        let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
        clipped.push_str("...");
        clipped
    }
    else
    {
        text.to_string()
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_reason_becomes_a_sentence()
    {
        assert_eq!(as_sentence("the save holds 11"), "The save holds 11.");
        assert_eq!(as_sentence("Closed."), "Closed.");
    }
}
