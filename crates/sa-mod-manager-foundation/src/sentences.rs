//! Reasons as sentences. An error says why in the middle of one; a page and a
//! report show the same reason on a line of its own.

/// A reason as a sentence of its own: with a capital first and one stop at the end.
/// The address of a field in front, such as `player.cash`, stays as it is written.
#[must_use]
pub fn as_sentence(reason: &str) -> String
{
    let reason = reason.trim();
    let end = if reason.ends_with(['.', '!', '?']) { "" } else { "." };
    let first_word = reason.split_whitespace().next().unwrap_or_default();
    if first_word.trim_end_matches(['.', ',', ':', '!', '?', '\u{2026}']).contains(['.', '_', '['])
    {
        return format!("{reason}{end}");
    }
    let mut letters = reason.chars();
    let first: String = letters.next().map(|letter| return letter.to_uppercase().collect()).unwrap_or_default();
    return format!("{first}{}{end}", letters.as_str());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_reason_begins_with_a_capital_and_ends_with_one_stop()
    {
        assert_eq!(as_sentence("the save holds 11"), "The save holds 11.");
        assert_eq!(as_sentence(" closed. "), "Closed.");
        assert_eq!(as_sentence("who is there?"), "Who is there?");
        assert_eq!(as_sentence("well... he left"), "Well... he left.");
    }

    #[test]
    fn an_address_in_front_stays_as_it_is_written()
    {
        assert_eq!(as_sentence("player.cash goes from 0 to 100"), "player.cash goes from 0 to 100.");
        assert_eq!(as_sentence("shown[0] goes from 0 to 100"), "shown[0] goes from 0 to 100.");
        assert_eq!(as_sentence("`player.cash` is closed."), "`player.cash` is closed.");
    }
}
