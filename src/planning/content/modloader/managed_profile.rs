//! The profile the program writes into the loader's config for each profile of
//! its own.

use super::{LoaderProfiles, folder_config::answered_text};
use std::collections::BTreeMap;

pub(crate) struct ModLoaderManagedProfileRender<'a>
{
    pub(crate) existing: Option<&'a str>,
    pub(crate) profile: &'a str,
    pub(crate) parent: &'a str,
    pub(crate) limit: i32,
    pub(crate) folder_priorities: &'a BTreeMap<String, i32>,
    pub(crate) ignore_folders: &'a [String],
    pub(crate) ignore_files: &'a [String],
}

impl LoaderProfiles<'_>
{
    /// The profile the loader uses while its config names no other.
    pub(crate) fn default_name(&self) -> &str
    {
        return &self.declared.default;
    }

    /// The name of the profile the program writes for `profile_name`. The
    /// plugin spells it the way the config can hold it; an answer without the
    /// package's prefix is not a name this package asked for.
    pub(crate) fn managed_name(&self, profile_name: &str) -> String
    {
        let prefix = &self.declared.managed_prefix;
        let answer = self.rules.ask("managed_profile_name", serde_json::json!({ "profile": profile_name }));
        return answered_text(answer, "name")
            .filter(|name| return name.starts_with(prefix.as_str()))
            .unwrap_or_else(|| return format!("{prefix}{profile_name}"));
    }

    /// The headers of the program's sections, for a message: `[…name*]`.
    pub(crate) fn managed_sections(&self) -> String
    {
        let named = self.section_prefix_of(&format!("{}*", self.declared.managed_prefix));
        return format!("[{}]", named.trim_end_matches(|end: char| return end != '*' && !end.is_alphanumeric()));
    }

    /// The profile the program's own inherits, when `active` is in use: that
    /// one, so the person's settings still count, unless the program wrote it.
    pub(crate) fn managed_parent(&self, active: &str) -> String
    {
        let prefix = self.declared.managed_prefix.to_lowercase();
        let is_managed = active.to_lowercase().starts_with(&prefix);
        return if is_managed { self.declared.default.clone() } else { active.to_string() };
    }

    /// How the names of the sections of `profile` begin.
    pub(crate) fn section_prefix_of(&self, profile: &str) -> String
    {
        return self.declared.section_prefix_of(profile);
    }

    /// The name of the section with the priorities of `profile`.
    pub(crate) fn priority_section_of(&self, profile: &str) -> String
    {
        let section = self.declared.rule_sections.first().map(String::as_str).unwrap_or_default();
        return format!("{}{section}", self.section_prefix_of(profile));
    }

    /// Whether `ini` holds a section with rules of `profile`. One whose mods
    /// are all switched off has ignored folders and no priorities, so any of
    /// the sections counts.
    pub(crate) fn has_rules(&self, ini: &str, profile: &str) -> bool
    {
        let prefix = self.section_prefix_of(profile);
        let headers: Vec<String> =
            self.declared.rule_sections.iter().map(|section| return format!("[{prefix}{section}]")).collect();
        return ini
            .lines()
            .any(|line| return headers.iter().any(|header| return line.trim().eq_ignore_ascii_case(header)));
    }

    /// The argument that starts the game with a profile.
    pub(crate) fn launch_argument(&self) -> Option<&str>
    {
        return self.declared.launch_argument.as_deref();
    }

    /// Whether `args` already choose what the loader loads. It takes only one
    /// such choice, and a person's own must not be overridden.
    pub(crate) fn is_chosen_by(&self, args: &[String]) -> bool
    {
        let mut choices = self.declared.exclusive_arguments.iter().chain(&self.declared.launch_argument);
        return choices.any(|choice| return args.iter().any(|arg| return arg.trim().eq_ignore_ascii_case(choice)));
    }

    /// The config with the program's profile written into it. `None` when it
    /// says the same already.
    pub(crate) fn render_managed(&self, request: ModLoaderManagedProfileRender<'_>) -> Option<String>
    {
        let payload = serde_json::json!({
            "existing": request.existing,
            "profile": request.profile,
            "parent": request.parent,
            "limit": request.limit,
            "folder_priorities": request.folder_priorities,
            "ignore_folders": request.ignore_folders,
            "ignore_files": request.ignore_files,
        });
        return answered_text(self.rules.ask("render_managed_profile", payload), "rendered");
    }
}
