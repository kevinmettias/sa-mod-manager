//! The text form.

use sa_mod_manager_foundation::app_error::AppError;
use super::{DEEPEST, Table, Value};
use crate::vdf_tokens::{VdfTokenKind, tokenize_vdf};

/// Read a whole file: a table whose keys are those that stand at its outside,
/// most often one.
pub fn read_text(text: &str) -> Result<Table, AppError>
{
    let mut open: Vec<(String, Table)> = Vec::new();
    let mut table = Table::default();
    let mut key: Option<String> = None;
    for token in tokenize_vdf(text.strip_prefix('\u{feff}').unwrap_or(text))?
    {
        match token.kind
        {
            // `[$WIN32]` after a value says for which system it is.
            VdfTokenKind::Bare if key.is_none() && token.value.starts_with('[') => {}
            VdfTokenKind::Str | VdfTokenKind::Bare => match key.take()
            {
                None => key = Some(token.value),
                Some(name) => table.push(name, Value::Text(token.value)),
            },
            VdfTokenKind::Open =>
            {
                let name = key.take().ok_or_else(|| return broken("a table without a key", token.start))?;
                if open.len() >= DEEPEST
                {
                    return Err(broken("tables too deep in each other", token.start));
                }
                open.push((name, std::mem::take(&mut table)));
            }
            VdfTokenKind::Close =>
            {
                let (name, mut outer) = open.pop().ok_or_else(|| return broken("a `}` too many", token.start))?;
                std::mem::swap(&mut table, &mut outer);
                table.push(name, Value::Table(outer));
            }
        }
    }
    if !open.is_empty() || key.is_some()
    {
        return Err(broken("it ends early", text.len()));
    }
    return Ok(table);
}

fn broken(reason: &str, at: usize) -> AppError
{
    return AppError::Usage(format!("not a file of Steam's: {reason}, at byte {at}"));
}
