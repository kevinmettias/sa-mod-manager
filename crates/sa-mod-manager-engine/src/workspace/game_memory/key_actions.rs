//! What a key does while the game is played. In the table of the person each key belongs to one line of text, which says
//! what: `money` holds the money or lets it go, `money+=1000` adds to it, `vehicles within 5: doors=1` opens the car
//! that one stands at, and `undo` takes the last change back.

use crate::prelude::AppError;
use sa_mod_manager_byte_editing::values::ValueKind;
use sa_mod_manager_live_memory::things::Things;
use super::GameMemory;
use super::remembered::of_key_id;

/// The line of the key that takes the last change back.
pub const TAKE_BACK: &str = "undo";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How
{
    To,
    More,
    Less,
}

impl How
{
    #[must_use]
    pub fn sign(self) -> &'static str
    {
        return match self
        {
            Self::To => "=",
            Self::More => "+=",
            Self::Less => "-=",
        };
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum KeyAction
{
    /// Hold an entry or let it go, and switch a script.
    Turn(String),
    /// Put remembered values back.
    Recall(String),
    /// Give an entry another value.
    Change { entry: String, how: How, value: String },
    /// Give a column of a list another value, for all that are no further away than this.
    ChangeList { list: String, within: Option<f64>, column: String, value: String },
    TakeBack,
}

/// `money+=1000` as the entry, how it changes, and by what.
fn change_in(text: &str) -> Option<(&str, How, &str)>
{
    let (before, value) = text.split_once('=')?;
    let (entry, how) = match before
    {
        _ if before.ends_with('+') => (before.strip_suffix('+')?, How::More),
        _ if before.ends_with('-') => (before.strip_suffix('-')?, How::Less),
        _ => (before, How::To),
    };
    return Some((entry.trim(), how, value.trim())).filter(|(entry, _, value)| return !entry.is_empty() && !value.is_empty());
}

impl KeyAction
{
    /// What the line of a key says.
    ///
    /// # Errors
    /// When it looks like a change and is none.
    pub fn parse(line: &str) -> Result<Self, AppError>
    {
        let line = line.trim();
        let wrong = || return AppError::Usage(format!("`{line}` is nothing that a key can do; it can be `money`, `money=5000`, `money+=1000`, `vehicles within 5: doors=1` or `{TAKE_BACK}`"));
        if line == TAKE_BACK
        {
            return Ok(Self::TakeBack);
        }
        if let Some(remembered) = of_key_id(line)
        {
            return Ok(Self::Recall(remembered.to_string()));
        }
        if let Some((whom, change)) = line.split_once(':')
        {
            let (list, within) = match whom.split_once(" within ")
            {
                Some((list, most)) => (list, Some(most.trim().parse::<f64>().ok().filter(|most| return most.is_finite() && *most >= 0.0).ok_or_else(wrong)?)),
                None => (whom, None),
            };
            let (column, how, value) = change_in(change).ok_or_else(wrong)?;
            if how != How::To || list.trim().is_empty()
            {
                return Err(wrong());
            }
            return Ok(Self::ChangeList { list: list.trim().to_string(), within, column: column.to_string(), value: value.to_string() });
        }
        if line.contains('=')
        {
            let (entry, how, value) = change_in(line).ok_or_else(wrong)?;
            if how != How::To && value.parse::<f64>().is_err()
            {
                return Err(wrong());
            }
            return Ok(Self::Change { entry: entry.to_string(), how, value: value.to_string() });
        }
        return if line.is_empty() { Err(wrong()) } else { Ok(Self::Turn(line.to_string())) };
    }

    /// The line that says so.
    #[must_use]
    pub fn line(&self) -> String
    {
        return match self
        {
            Self::Turn(entry) => entry.clone(),
            Self::Recall(remembered) => super::remembered::key_id(remembered),
            Self::Change { entry, how, value } => format!("{entry}{}{value}", how.sign()),
            Self::ChangeList { list, within, column, value } => format!("{list}{}: {column}={value}", within.map(|most| return format!(" within {most}")).unwrap_or_default()),
            Self::TakeBack => TAKE_BACK.to_string(),
        };
    }
}

impl GameMemory
{
    /// Change a value by an amount, or to one. It stays between the limits that the entry has. Returns what it is then.
    pub fn change_value(&self, id: &str, how: How, value: &str) -> Result<String, AppError>
    {
        let (entry, names) = (self.entry(id)?, self.names());
        let text = if how == How::To
        {
            value.to_string()
        }
        else
        {
            let nowhere = || return AppError::Usage(format!("`{}` is nowhere at the moment", entry.name));
            let no_number = || return AppError::Usage(format!("`{}` is no number that something can be added to", entry.name));
            let now = entry.read(&self.program, &names).text.ok_or_else(nowhere)?;
            let (now, by) = now.parse::<f64>().ok().zip(value.parse::<f64>().ok()).ok_or_else(no_number)?;
            let wanted = if how == How::More { now + by } else { now - by };
            let wanted = wanted.max(entry.min.unwrap_or(f64::NEG_INFINITY)).min(entry.max.unwrap_or(f64::INFINITY));
            let is_real = matches!(entry.kind.as_deref().map(ValueKind::parse), Some(Ok(ValueKind::Number(kind, _))) if kind.is_real());
            if is_real { wanted.to_string() } else { format!("{wanted:.0}") }
        };
        self.change(&format!("{} {} {value}", entry.name, how.sign()), |program| return entry.write(program, &names, &text).map_err(AppError::Usage))?;
        return Ok(text);
    }

    /// Give a column of a list a value, for all that are no further away than `within`. Returns for how many.
    pub fn change_list(&self, list: &str, within: Option<f64>, column: &str, value: &str) -> Result<usize, AppError>
    {
        let things: &Things = self.lists.iter().find(|things| return things.id == list).ok_or_else(|| return AppError::Usage(format!("no list `{list}` is known for this version of the game")))?;
        let column = things.column(column).ok_or_else(|| return AppError::Usage(format!("{} have no `{column}`", things.name)))?;
        let seen = things.look(&self.program).map_err(AppError::Usage)?;
        let is_near = |away: Option<f64>| return within.is_none_or(|most| return away.is_some_and(|away| return away <= most));
        let places: Vec<(u64, u64)> = seen.iter().filter(|thing| return is_near(thing.away)).map(|thing| return (thing.slot, thing.at)).collect();
        if places.is_empty()
        {
            return Err(AppError::Usage(format!("none of {} is near enough", things.name)));
        }
        let what = format!("{} = {value} for {} of {}", column.name, places.len(), things.name);
        return self.change(&what, |program| return things.write(program, column, &places, value).map_err(AppError::Usage));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_line_says_what_a_key_does_and_is_written_the_same_again()
    {
        let change = |entry: &str, how: How, value: &str| return KeyAction::Change { entry: entry.to_string(), how, value: value.to_string() };
        let list = |within: Option<f64>| return KeyAction::ChangeList { list: "vehicles".to_string(), within, column: "doors".to_string(), value: "1".to_string() };
        for (line, action) in [
            ("money", KeyAction::Turn("money".to_string())),
            ("remembered:race", KeyAction::Recall("race".to_string())),
            ("money=5000", change("money", How::To, "5000")),
            ("money+=1000", change("money", How::More, "1000")),
            ("max-health-=2.5", change("max-health", How::Less, "2.5")),
            ("vehicles: doors=1", list(None)),
            ("vehicles within 5: doors=1", list(Some(5.0))),
            ("undo", KeyAction::TakeBack),
        ]
        {
            let parsed = KeyAction::parse(line).unwrap_or_else(|why| panic!("{line}: {why}"));
            assert_eq!((&parsed, parsed.line().as_str()), (&action, line));
        }
        assert_eq!(KeyAction::parse(" money += 1000 ").expect("a change").line(), "money+=1000");
        for wrong in ["", "=5", "money=", "money+=many", "vehicles:", "vehicles within far: doors=1", "vehicles within -1: doors=1", "vehicles: doors+=1", ": doors=1"]
        {
            assert!(KeyAction::parse(wrong).is_err(), "{wrong}");
        }
    }
}
