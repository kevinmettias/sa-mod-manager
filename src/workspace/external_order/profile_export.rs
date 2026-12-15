//! Writing a profile's order as an MO2 `modlist.txt` or a Bethesda-style `plugins.txt`.

use crate::prelude::{
    AppError, Path, ProfileModEntry, Serialize, load_profile_for_edit, log_info,
    read_separators, state_directory, write_text_atomic,
};
use super::ExternalOrderFormat;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExportOrderReport
{
    pub(crate) profile: String,
    /// `mo2` for a Mod Organizer `modlist.txt`, `plugins` for a Bethesda-style
    /// `plugins.txt` list of enabled entries.
    pub(crate) format: String,
    pub(crate) path: String,
    pub(crate) mods: usize,
    pub(crate) enabled: usize,
    pub(crate) disabled: usize,
}

/// Write the profile's current order in a format another manager reads: MO2's
/// `modlist.txt` (highest priority first, `+`/`-` prefixed) or a Bethesda-style
/// `plugins.txt` list (`*` on enabled plugins, unprefixed for disabled ones, in
/// load order). This is the inverse of [`super::import_profile_order`], so an order
/// can move through a mature tool and come back unchanged.
pub(crate) fn export_profile_order(
    game_root: &Path,
    profile_name: &str,
    path: &Path,
    format: ExternalOrderFormat,
) -> Result<ExportOrderReport, AppError>
{
    let mo2 = format == ExternalOrderFormat::Mo2;
    let profile = load_profile_for_edit(game_root, profile_name)?;
    // A higher `load_order` loads later and wins; MO2 lists the winner first.
    // A run applies tied mods in id order, so the later id wins the tie: this
    // is the run's order reversed, tie-break included.
    let mut entries: Vec<&ProfileModEntry> = profile.mods.iter().collect();
    entries.sort_by(|left, right| {
        right
            .load_order
            .cmp(&left.load_order)
            .then_with(|| right.id.cmp(&left.id))
    });
    let enabled = entries.iter().filter(|entry| entry.enabled).count();
    let disabled = entries.iter().filter(|entry| !entry.enabled).count();
    let mut lines = Vec::new();
    if mo2
    {
        let separators = read_separators(&state_directory(game_root), profile_name);
        // `entries` is highest-priority first; positions index the ascending
        // list the UI renders, so walk it from the other end.
        let mut ascending: Vec<&ProfileModEntry> = entries.clone();
        ascending.reverse();
        // A separator at or past the end renders below every mod in the
        // ascending view, which is the top of an MO2 list.
        for separator in separators
            .iter()
            .filter(|separator| separator.position >= ascending.len())
        {
            lines.push(format!("+{}_separator", separator.name));
        }
        for (index, entry) in ascending.iter().enumerate().rev()
        {
            let marker = if entry.enabled
                         {
                '+'
                         }
            else
                         {
                '-'
                         };
            lines.push(format!("{marker}{}", entry.id));
            for separator in separators
                .iter()
                .filter(|separator| separator.position == index)
            {
                lines.push(format!("+{}_separator", separator.name));
            }
        }
    }
    else
    {
        for entry in entries.iter().rev()
        {
            let marker = if entry.enabled
                         {
                "*"
                         }
            else
                         {
                ""
                         };
            lines.push(format!("{marker}{}", entry.id));
        }
    }
    write_text_atomic(path, &lines.join("\r\n"))?;
    log_info!(
        "exported load order of profile `{profile_name}` to {}",
        path.display()
    );
    let format_name = if mo2
                      {
        "mo2"
                      }
    else
                      {
        "plugins"
                      };
    return Ok(ExportOrderReport {
        profile: profile_name.to_string(),
        format: format_name.to_string(),
        path: path.display().to_string(),
        mods: entries.len(),
        enabled,
        disabled,
    });
}
