//! `memory trace`: what the game does from one place in its code on, instruction by instruction.

use crate::live_memory::space::Space;
use crate::live_memory::system::trace::{End, Step};
use crate::prelude::AppError;
use crate::workspace::game_memory::Purpose;
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use super::{Given, count, open, print_json_report};

const USUAL_STEPS: usize = 100;
const USUAL_SECONDS: u64 = 20;

pub(super) fn trace(mut given: Given) -> Result<(), AppError>
{
    let place = given.word("place")?;
    given.nothing_more()?;
    let memory = open(&given, Purpose::Change)?;
    let at = memory.place(&place)?;
    let most = given.parsed("--limit", count)?.unwrap_or(USUAL_STEPS).max(1);
    let seconds = given.parsed("--for", |text| return text.parse::<u64>().map_err(|_| return format!("`{text}` is no number of seconds")))?.unwrap_or(USUAL_SECONDS);
    if !given.is_json()
    {
        println!("waiting up to {seconds} seconds for the game to come to {}", memory.program.name_of(at));
    }
    let trace = memory.trace(at, most, given.has("--calls"), Duration::from_secs(seconds), &AtomicBool::new(false))?;
    if given.is_json()
    {
        let end = match trace.end
        {
            End::NeverThere => "never-there",
            End::Returned => "returned",
            End::Enough => "enough",
            End::Stopped => "stopped",
        };
        let steps: Vec<_> = trace.steps.iter().map(|step| {
            let registers: serde_json::Map<String, serde_json::Value> = step.registers.iter().map(|(name, value)| return ((*name).to_string(), (*value).into())).collect();
            return serde_json::json!({ "at": step.at, "place": step.place, "text": step.text, "depth": step.depth, "registers": registers });
        }).collect();
        return print_json_report(&serde_json::json!({ "steps": steps, "end": end }));
    }
    let mut before: Option<&Step> = None;
    for step in &trace.steps
    {
        println!("{:<28} {}{:<36} {}", step.place, "  ".repeat(step.depth), step.text, step.news_since(before));
        before = Some(step);
    }
    let count = trace.steps.len();
    println!("{}", match trace.end
    {
        End::NeverThere => "the game did not come there in this time".to_string(),
        End::Returned => format!("{count} instructions, up to the end of the function"),
        End::Enough => format!("{count} instructions; --limit follows it further"),
        End::Stopped => format!("{count} instructions, until the time was over"),
    });
    return Ok(());
}
