//! Counts and endings as the findings say them.

use crate::game_launch::crash_in_words;

/// `1 file is` or `4 files are`: the count with the words that fit it.
pub(super) fn counted(count: usize, one: &str, several: &str) -> String
{
    return if count == 1 { format!("1 {one}") } else { format!("{count} {several}") };
}

/// How the game ended, as a sentence.
pub(super) fn how_it_ended(exit_code: Option<i64>) -> String
{
    return match exit_code
    {
        None => "It is not known how the game ended.".to_string(),
        Some(0) => "The game ended by itself.".to_string(),
        Some(code) => match i32::try_from(code).ok().and_then(crash_in_words)
        {
            Some(crash) => format!("The game {crash}."),
            None => format!("The game ended with the exit code {code}."),
        },
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn an_ending_is_a_sentence()
    {
        assert_eq!(how_it_ended(Some(3)), "The game ended with the exit code 3.");
        assert_eq!(how_it_ended(Some(-1_073_741_819)), "The game crashed with an access violation (0xc0000005).");
        assert_eq!(how_it_ended(None), "It is not known how the game ended.");
    }

    #[test]
    fn a_count_has_the_words_that_fit_it()
    {
        assert_eq!([1, 4].map(|count| return counted(count, "file is", "files are")), ["1 file is", "4 files are"]);
    }
}
