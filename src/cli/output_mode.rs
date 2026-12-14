//! Whether a command prints its report for humans or as JSON, and the JSON printer.

use crate::prelude::{AppError, Serialize};

/// How a command presents its result: a JSON document, or the human default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReportFormat
{
    Json,
    Human,
}

/// Whether a CLI report is printed for humans or as JSON.
#[derive(Clone, Copy)]
pub(crate) enum OutputMode
{
    Human,
    Json,
}

impl OutputMode
{
    pub(crate) fn is_json(self) -> bool
    {
        return matches!(self, OutputMode::Json);
    }

    pub(super) fn from_json(value: bool) -> Self
    {
        return if value { OutputMode::Json } else { OutputMode::Human };
    }
}

pub(super) fn print_json_report<Payload: Serialize>(value: &Payload) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| AppError::Tool(format!("serialize report: {err}")))?;
    println!("{text}");
    return Ok(());
}
