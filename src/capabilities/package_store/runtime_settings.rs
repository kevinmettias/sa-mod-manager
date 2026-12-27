//! How a `folder-priorities` runtime in `infrastructure.toml` numbers its mod
//! folders, and how it keeps named profiles in its config file.

use super::{optional_string_list, optional_text, refuse_unknown_fields, required_text};

/// Stands for a profile's name in `section_prefix`.
pub(crate) const PROFILE_PLACEHOLDER: &str = "{profile}";

/// Two folders can be ordered only with two priorities.
pub(crate) const LEAST_PRIORITY_LIMIT: i32 = 2;

const PRIORITY_FIELDS: [&str; 2] = ["default", "limit"];

const PROFILE_FIELDS: [&str; 6] = [
    "default",
    "managed_prefix",
    "section_prefix",
    "rule_sections",
    "launch_argument",
    "exclusive_arguments",
];

/// The numbers a runtime orders its mod folders by: the higher one wins, and 0
/// switches a folder off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RuntimePriorityScale
{
    /// The priority of a folder nothing gives another one.
    pub(crate) default: i32,
    /// The highest priority, unless the runtime's config file sets another.
    pub(crate) limit: i32,
}

/// A runtime whose entry has no `priorities` table counts to a hundred.
impl Default for RuntimePriorityScale
{
    fn default() -> Self
    {
        return Self { default: 50, limit: 100 };
    }
}

/// How a runtime keeps profiles in its config file: named sets of rules, one of
/// them in use. The program writes the order of a run into a profile of its own
/// and starts the game with that one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeProfilesSpec
{
    /// The profile in use while the config file names no other.
    pub(crate) default: String,
    /// How the names of the profiles the program writes begin.
    pub(crate) managed_prefix: String,
    /// How the names of a profile's sections begin, with `{profile}` for its name.
    pub(crate) section_prefix: String,
    /// The sections that hold a profile's rules for mods, the one with the
    /// priorities first. A profile without any of them has nothing to start the
    /// game with.
    pub(crate) rule_sections: Vec<String>,
    /// The argument before the name of the profile the game starts with.
    pub(crate) launch_argument: Option<String>,
    /// Arguments by which a person chooses what loads, so that no profile is
    /// added to them.
    pub(crate) exclusive_arguments: Vec<String>,
}

impl RuntimeProfilesSpec
{
    /// How the names of the sections of `profile` begin.
    pub(crate) fn section_prefix_of(&self, profile: &str) -> String
    {
        return self.section_prefix.replace(PROFILE_PLACEHOLDER, profile);
    }
}

/// Parse the `priorities` table of the runtime described by `table`.
pub(super) fn parse_priorities(table: &toml::Table) -> Result<RuntimePriorityScale, String>
{
    let Some(value) = table.get("priorities") else
    {
        return Ok(RuntimePriorityScale::default());
    };
    let Some(scale) = value.as_table() else
    {
        return Err("`priorities` must be a table".to_string());
    };
    let named = |reason: String| return format!("`priorities`: {reason}");
    refuse_unknown_fields(scale, &PRIORITY_FIELDS).map_err(named)?;
    let limit = whole_number(scale, "limit").map_err(named)?;
    if limit < LEAST_PRIORITY_LIMIT
    {
        return Err(named(format!("`limit` must be {LEAST_PRIORITY_LIMIT} or more")));
    }
    let default = whole_number(scale, "default").map_err(named)?;
    if !(1..=limit).contains(&default)
    {
        return Err(named(format!("`default` must be from 1 to the `limit` {limit}")));
    }
    return Ok(RuntimePriorityScale { default, limit });
}

fn whole_number(table: &toml::Table, key: &str) -> Result<i32, String>
{
    return table
        .get(key)
        .and_then(toml::Value::as_integer)
        .and_then(|number| return i32::try_from(number).ok())
        .ok_or_else(|| return format!("`{key}` must be a whole number"));
}

/// Parse the `profiles` table of the runtime described by `table`.
pub(super) fn parse_profiles(table: &toml::Table) -> Result<Option<RuntimeProfilesSpec>, String>
{
    let Some(value) = table.get("profiles") else
    {
        return Ok(None);
    };
    let Some(profiles) = value.as_table() else
    {
        return Err("`profiles` must be a table".to_string());
    };
    let named = |reason: String| return format!("`profiles`: {reason}");
    refuse_unknown_fields(profiles, &PROFILE_FIELDS).map_err(named)?;
    if !table.contains_key("config_file")
    {
        return Err(named("the runtime needs a `config_file` to keep them in".to_string()));
    }
    let default = one_line(required_text(profiles, "default").map_err(named)?, "default").map_err(named)?;
    let managed_prefix =
        one_line(required_text(profiles, "managed_prefix").map_err(named)?, "managed_prefix").map_err(named)?;
    let section_prefix =
        one_line(required_text(profiles, "section_prefix").map_err(named)?, "section_prefix").map_err(named)?;
    if !section_prefix.contains(PROFILE_PLACEHOLDER)
    {
        return Err(named(format!("`section_prefix` must contain `{PROFILE_PLACEHOLDER}`")));
    }
    let rule_sections = one_line_list(profiles, "rule_sections").map_err(named)?;
    if rule_sections.is_empty()
    {
        return Err(named("`rule_sections` must name at least one section".to_string()));
    }
    let launch_argument = optional_text(profiles, "launch_argument").map_err(named)?;
    let exclusive_arguments = one_line_list(profiles, "exclusive_arguments").map_err(named)?;
    if launch_argument.is_none() && !exclusive_arguments.is_empty()
    {
        return Err(named("`exclusive_arguments` say when `launch_argument` is not added, so it is needed too".to_string()));
    }
    return Ok(Some(RuntimeProfilesSpec {
        default,
        managed_prefix,
        section_prefix,
        rule_sections,
        launch_argument,
        exclusive_arguments,
    }));
}

fn one_line_list(table: &toml::Table, key: &str) -> Result<Vec<String>, String>
{
    return optional_string_list(table, key)?
        .iter()
        .map(|text| return one_line(text, key))
        .collect();
}

fn one_line(text: &str, key: &str) -> Result<String, String>
{
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_control)
    {
        return Err(format!("`{key}` must be a single line"));
    }
    return Ok(text.to_string());
}

#[cfg(test)]
mod tests;
