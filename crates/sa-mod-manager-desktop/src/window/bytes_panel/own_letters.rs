//! Finding a text that stands in letters of the game's own: the search for it tells the table as well.

use std::sync::Arc;
use eframe::egui;
use crate::byte_editing::search::Match;
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::text_table::{Guess, guess_table};
use crate::prelude::AppError;
use super::BytesPanelState;
use super::template_run::content;
use super::super::own_thread::Job;

/// Whoever knows one text needs no more places of it than this.
const MOST_GUESSES: usize = 100;

/// A search for the text in other letters.
pub(crate) struct LetterSearch
{
    job: Job<Vec<Guess>>,
    text: String,
}

impl BytesPanelState
{
    /// Look for the text in the search field in letters that nobody knows yet.
    pub(crate) fn find_letters(&mut self, context: &egui::Context) -> Result<(), AppError>
    {
        let Some(open) = &self.open else
        {
            return Ok(());
        };
        let (source, text) = (content(open)?, self.search.clone());
        let sought = text.clone();
        let job = Job::begin(context, move |_| return guess_table(&source, 0..source.end(), &sought, MOST_GUESSES).map_err(AppError::Usage));
        self.letters = Some(LetterSearch { job, text });
        return Ok(());
    }

    /// Take in what was found, and read the texts with it.
    pub(crate) fn follow_letters(&mut self) -> Result<(), AppError>
    {
        let Some((done, text)) = self.letters.as_ref().and_then(|letters| return Some((letters.job.take()?, letters.text.clone()))) else
        {
            return Ok(());
        };
        self.letters = None;
        let found = done?;
        let Some(first) = found.first() else
        {
            return Err(AppError::Usage(format!("`{text}` is not in this file, not even in other letters that stand in the usual order")));
        };
        let length = text.chars().count().saturating_mul(first.width);
        self.found = found.iter().filter(|guess| return guess.table == first.table).map(|guess| return Match { at: guess.at, length }).collect();
        self.table = Some((format!("from \u{201c}{text}\u{201d}"), Arc::new(first.table.clone())));
        let first = first.at;
        self.go_to(first, u64::try_from(length).unwrap_or(1));
        return Ok(());
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;
    use std::time::{Duration, Instant};

    #[test]
    fn a_text_in_other_letters_is_found_and_the_rest_can_be_read()
    {
        let path = test_fixture_root("bytes-letters").join("text.dat");
        let hidden: Vec<u8> = b"grove street ... families".iter().map(|letter| return letter.wrapping_add(0x51)).collect();
        std::fs::write(&path, [vec![0; 20], hidden].concat()).expect("a file");
        let context = egui::Context::default();
        let mut panel = BytesPanelState::default();
        panel.open(&path).expect("opened");
        let mut look = |text: &str, panel: &mut BytesPanelState| {
            panel.search = text.to_string();
            panel.find_letters(&context).expect("it begins");
            let begun = Instant::now();
            while panel.letters.is_some()
            {
                assert!(begun.elapsed() < Duration::from_secs(20), "it does not end");
                std::thread::sleep(Duration::from_millis(5));
                panel.follow_letters()?;
            }
            return Ok::<(), AppError>(());
        };
        look("families", &mut panel).expect("found");
        assert_eq!((panel.marked(), panel.found.len()), (37..45, 1));
        let (_, table) = panel.table.clone().expect("a table");
        assert_eq!(table.decode(&[0xB8, 0xC3]), "gr");
        let why = look("something else", &mut panel).expect_err("it is not there").to_string();
        assert!(why.contains("not even in other letters"), "{why}");
        assert!(look("aa", &mut panel).expect_err("too short").to_string().contains("different letters"));
    }
}
