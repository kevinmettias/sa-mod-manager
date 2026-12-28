//! What a run of the active profile puts into the game folder. Between runs
//! these files are not there, and that is as it should be: the checks look at
//! the game as it is while somebody plays.

use super::{Finding, FindingDraft, Path, Severity, collect_bootstrap_plan, library_bootstrap_providers, read_active_profile, slash_path};
use crate::workspace::plugin_libraries::plugins_without_libraries;
use crate::workspace::inspect_infrastructure;
use crate::workspace::run_plan::{RunPlanPlacement, collect_played_files};
use sa_mod_manager_packages::adapter_codecs::LaidOver;

/// The files of one run.
#[derive(Default)]
pub(super) struct RunContent
{
    placements: Vec<RunPlanPlacement>,
    /// Their places in the game folder in lower case, in the same order.
    places: Vec<String>,
}

impl RunContent
{
    /// Nothing for a profile whose run cannot be planned: another finding says
    /// why, and the game folder is looked at as it is.
    pub(super) fn of_active_profile(game_root: &Path) -> Self
    {
        let placements = collect_played_files(game_root, &read_active_profile(game_root)).unwrap_or_default();
        let place = |placement: &RunPlanPlacement| {
            let relative = placement.destination.strip_prefix(game_root).unwrap_or(&placement.destination);
            return slash_path(relative).to_lowercase();
        };
        let places = placements.iter().map(place).collect();
        return Self { placements, places };
    }

    /// The file a run puts here, or one that it puts into the folder of this
    /// name.
    fn placement_at(&self, relative: &str) -> Option<&RunPlanPlacement>
    {
        let wanted = relative.replace('\\', "/").trim_matches('/').to_lowercase();
        let within = format!("{wanted}/");
        let index = self.places.iter().position(|place| return *place == wanted || place.starts_with(&within))?;
        return self.placements.get(index);
    }

    /// Whether this file or folder of the game is there during a run.
    pub(super) fn brings(&self, relative: &str) -> bool
    {
        return self.placement_at(relative).is_some();
    }

    /// Whether a run brings a file of this name, into whatever folder: a loader
    /// has folders of its own.
    pub(super) fn brings_somewhere(&self, name: &str) -> bool
    {
        let name = name.to_lowercase();
        return self.places.iter().any(|place| return place.rsplit('/').next() == Some(name.as_str()));
    }

    /// The files of the run, for a check that reads below `readable_root`.
    pub(super) fn laid_over(&self, readable_root: &Path) -> LaidOver
    {
        let mut laid = LaidOver::default();
        for placement in &self.placements
        {
            if let Ok(relative) = placement.destination.strip_prefix(readable_root)
            {
                laid.lay(&slash_path(relative), placement.source.clone());
            }
        }
        return laid;
    }

    /// Say once what the game needs and only has during a run.
    pub(super) fn report_what_it_brings(&self, inspected_root: &Path, findings: &mut Vec<Finding>)
    {
        let missing = inspect_infrastructure(inspected_root).into_iter().filter(|item| return !item.present);
        let brought: Vec<(String, String)> = missing
            .filter_map(|item| {
                let placement = self.placement_at(&item.relative)?;
                return Some((item.label, format!("{} from {}", item.relative, placement.mod_id)));
            })
            .collect();
        let (names, evidence): (Vec<String>, Vec<String>) = brought.into_iter().unzip();
        let Some((last, others)) = names.split_last() else
        {
            return;
        };
        let title = if others.is_empty() { format!("{last} comes with a run") } else { format!("{} and {last} come with a run", others.join(", ")) };
        let names = others.iter().chain([last]).map(|name| return name.to_string()).collect::<Vec<_>>().join(", ");
        FindingDraft::new("bootstrap", "bootstrap.comes_with_a_run", Severity::Info, &title)
            .fact("Comes with a run", names)
            .detail("Mods of this profile bring what the game needs here, so it is in the game folder only while you play.")
            .evidence(evidence)
            .push(findings);
    }

    /// Name each plugin that Windows will not load. Neither its loader nor the
    /// game says anything about it.
    pub(super) fn report_plugins_that_do_not_start(&self, game_root: &Path, findings: &mut Vec<Finding>)
    {
        let plan = collect_bootstrap_plan(game_root, &read_active_profile(game_root));
        let installable = plan.map(|plan| return plan.files).unwrap_or_default();
        for plugin in plugins_without_libraries(game_root, &self.placements)
        {
            let missing = plugin.missing_in_words();
            let verb = if plugin.missing.len() == 1 { "is" } else { "are" };
            let names: Vec<&str> = plugin.missing.iter().map(String::as_str).collect();
            let is_missing = |place: &str| return names.iter().any(|name| return place.rsplit('/').next().is_some_and(|last| return last.eq_ignore_ascii_case(name)));
            let from = installable.iter().find(|file| return is_missing(&file.destination)).map(|file| return file.mod_id.clone());
            let fix = match (&from, library_bootstrap_providers(game_root, &names).first())
            {
                (Some(mod_id), _) => format!("`bootstrap-install {mod_id}` puts {missing} into the game folder."),
                (None, Some((mod_id, file))) => format!("{file} is in the mod {mod_id}: turn that mod on in the profile."),
                (None, None) => format!("No mod in the library has {missing}: look for it where {} comes from.", plugin.mod_id),
            };
            FindingDraft::new(
                "runtime",
                &format!("plugin.{}.does_not_start", plugin.name.to_lowercase()),
                Severity::Warning,
                &format!("{} does not start: {missing} {verb} missing", plugin.name),
            )
            .detail("Windows skips a plugin when a library that it needs is not there, and the game says nothing. What builds on this plugin does nothing either.")
            .evidence(vec![format!("{} from {}", plugin.place, plugin.mod_id)])
            .fix(fix)
            .install_from(from)
            .push(findings);
        }
    }
}
