//! Asking Steam's public pages about a game. A question holds the number of the
//! app and nothing about the person: no account, no key, no cookie.

use sa_mod_manager_steam::online::{QUESTIONS, Question};
use std::io::Read;
use std::time::Duration;
use crate::prelude::AppError;
use super::{Ask, OnlineFacts, SteamApp};

const PATIENCE: Duration = Duration::from_secs(20);

/// The largest answer is some hundred kilobytes.
const LARGEST_ANSWER: u64 = 8 * 1024 * 1024;

/// Ask everything there is to ask. A question that fails leaves its older answer
/// and is told in `problems`.
pub(super) fn ask_everything(ask: &Ask<'_>, app: &SteamApp, facts: &mut OnlineFacts, now: u64, problems: &mut Vec<String>)
{
    for question in QUESTIONS
    {
        // Steam refuses the question for a game without achievements.
        if question == Question::GlobalPercents && app.achievements.is_empty()
        {
            continue;
        }
        let Some(address) = question.address(&app.app_id) else
        {
            problems.push(format!("`{}` is no number of an app", app.app_id));
            return;
        };
        let answered = ask(&address).and_then(|answer| return question.take_answer(&answer, facts, now));
        if let Err(error) = answered
        {
            problems.push(format!("Steam did not answer about {}: {error}", question.about()));
        }
    }
    facts.asked_unix = now;
}

/// The text at an address, over HTTPS alone.
pub(super) fn fetch(address: &str) -> Result<String, AppError>
{
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(PATIENCE)
        .timeout(PATIENCE)
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let response = agent.get(address).call().map_err(|error| match error
    {
        ureq::Error::Status(code, _) => AppError::Usage(format!("the answer was {code}")),
        // The error's own words can hold the whole address.
        ureq::Error::Transport(transport) => AppError::Tool(format!("no connection ({})", transport.kind())),
    })?;
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage("it led away from HTTPS".to_string()));
    }
    let mut text = String::new();
    response
        .into_reader()
        .take(LARGEST_ANSWER)
        .read_to_string(&mut text)
        .map_err(|error| return AppError::Tool(format!("the answer cannot be read: {error}")))?;
    return Ok(text);
}
