/// Remixed profile entries carry ModLoader priority 100 per slot.
#[cfg(test)]
const BASE_LOAD_ORDER: i32 = 100;
use crate::planning::{
    IndexedMod, LinePatch, PresetMixPlanPick, apply_line_patches, locate_source_for_target,
    parse_preset, read_preset_document, selected_mix_patches,
};
use crate::prelude::{
    AppError, AddProfilePatch, add_profile_patch, normalize_path, read_profile_json, state_directory,
};
use crate::workspace::compose::{profile_content_index, profile_mods};

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// The result of mixing one profile provider's config values into another's.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetProfileMix
{
    pub(crate) profile: String,
    pub(crate) target: String,
    /// The provider whose file the run writes (the profile winner).
    pub(crate) base_mod: String,
    /// The losing provider whose values are taken.
    pub(crate) overlay_mod: String,
    pub(crate) operations: usize,
    pub(crate) unmatched_keys: Vec<String>,
    pub(crate) unmatched_selectors: Vec<String>,
    pub(crate) applied: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MixProfilePresetRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    pub(crate) target: &'a str,
    /// The losing provider to remix from; the nearest loser when absent.
    pub(crate) overlay_mod: Option<&'a str>,
    pub(crate) selectors: &'a [String],
    pub(crate) dry_run: bool,
}

/// Remix a config the profile already deploys: take chosen settings from a
/// losing provider's copy of `target` and record them as profile patches, which
/// the run applies on top of the winner's copy. This is preset mixing for
/// ReShade/ENB and any other key=value config without writing a new file.
pub(crate) fn mix_profile_preset(
    request: MixProfilePresetRequest<'_>,
) -> Result<PresetProfileMix, AppError>
{
    let game_root = request.game_root;
    let profile = request.profile;
    let overlay_mod = request.overlay_mod;
    let selectors = request.selectors;
    let dry_run = request.dry_run;
    let target = normalize_path(request.target);
    let mods = profile_mods(game_root, profile)?;
    let deployed = deployed_target(game_root, profile, &mods, &target)?;
    let base_mod = deployed.base_mod.clone();
    let overlay_id = resolve_overlay_provider(&deployed, &target, overlay_mod)?;
    let by_id: BTreeMap<String, &IndexedMod> = mods
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let base_source = source_for(&by_id, &base_mod, &target)?;
    let overlay_source = source_for(&by_id, &overlay_id, &target)?;
    let base_text = deployed_text(game_root, profile, &target, &base_source)?;
    let overlay_text = read_preset_document(&overlay_source)?.text;
    let overlay_entries = parse_preset(&overlay_text);
    let mix = selected_mix_patches(&base_text, &overlay_entries, selectors);
        let patches = mix.patches;
        let unmatched_selectors = mix.unmatched_selectors;
    let outcome = apply_line_patches(&base_text, &patches);
    if !dry_run
    {
        for patch in &patches
        {
            record_preset_patch(game_root, profile, &target, patch)?;
        }
    }
    return Ok(PresetProfileMix {
        profile: profile.to_string(),
        target,
        base_mod,
        overlay_mod: overlay_id,
        operations: patches.len(),
        unmatched_keys: outcome.unmatched,
        unmatched_selectors,
        applied: !dry_run,
    });
}

/// A config target the profile deploys: its providers in load order and the
/// one whose file a run writes once the profile's winner rules apply, judged
/// exactly as the conflict report and the run judge it.
struct DeployedTarget
{
    providers: Vec<String>,
    base_mod: String,
}

/// Apply an ordered recipe of losing providers to one config the profile
/// deploys. Each pick sees the result of the previous ones, exactly like
/// `preset mix-plan`, but contributes `set-key` profile patches instead of a
/// new file — multi-source ReShade/ENB remixing recorded in one pass.
pub(crate) fn mix_profile_preset_plan(
    request: MixProfilePresetPlanRequest<'_>,
) -> Result<PresetProfileMixPlan, AppError>
{
    if request.picks.is_empty()
    {
        return Err(AppError::Usage(
            "preset mix-profile plan has no picks".to_string(),
        ));
    }
    let target = normalize_path(request.target);
    let mods = profile_mods(request.game_root, request.profile)?;
    let deployed = deployed_target(request.game_root, request.profile, &mods, &target)?;
    let base_mod = deployed.base_mod.clone();
    let by_id: BTreeMap<String, &IndexedMod> = mods
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let base_source = source_for(&by_id, &base_mod, &target)?;
    let mut text = deployed_text(request.game_root, request.profile, &target, &base_source)?;
    let mut recipes = Vec::new();
    let mut recorded: Vec<LinePatch> = Vec::new();
    for pick in request.picks
    {
        let overlay_id = resolve_overlay_provider(&deployed, &target, Some(&pick.from))?;
        let overlay_source = source_for(&by_id, &overlay_id, &target)?;
        let overlay_text = read_preset_document(&overlay_source)?.text;
        let overlay_entries = parse_preset(&overlay_text);
        let mix = selected_mix_patches(&text, &overlay_entries, &pick.only);
        let patches = mix.patches;
        let unmatched_selectors = mix.unmatched_selectors;
        let outcome = apply_line_patches(&text, &patches);
        text = outcome.text;
        recipes.push(PresetProfileMixPickReport {
            overlay_mod: overlay_id,
            operations: patches.len(),
            unmatched_keys: outcome.unmatched,
            unmatched_selectors,
        });
        recorded.extend(patches);
    }
    if !request.dry_run
    {
        for patch in &recorded
        {
            record_preset_patch(request.game_root, request.profile, &target, patch)?;
        }
    }
    let operations = recorded.len();
    return Ok(PresetProfileMixPlan {
        profile: request.profile.to_string(),
        target,
        base_mod,
        picks: recipes,
        operations,
        applied: !request.dry_run,
    });
}

/// Settings that differ between a deployed config's winner and a losing
/// provider's copy — the inspect-before-mixing counterpart of
/// `mix_profile_preset`.
pub(crate) fn diff_profile_preset(
    request: PresetProfileDiffRequest<'_>,
) -> Result<PresetProfileDifference, AppError>
{
    let game_root = request.game_root;
    let mods = profile_mods(game_root, request.profile)?;
    let target = normalize_path(request.target);
    let deployed = deployed_target(game_root, request.profile, &mods, &target)?;
    let base_mod = deployed.base_mod.clone();
    let overlay_mod = resolve_overlay_provider(&deployed, &target, request.overlay_mod)?;
    let by_id: BTreeMap<String, &IndexedMod> = mods
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let base_source = source_for(&by_id, &base_mod, &target)?;
    let overlay_source = source_for(&by_id, &overlay_mod, &target)?;
    let base_text = deployed_text(game_root, request.profile, &target, &base_source)?;
    let overlay_text = read_preset_document(&overlay_source)?.text;
    let overlay_entries = parse_preset(&overlay_text);
    return Ok(PresetProfileDifference {
        target,
        base_mod,
        overlay_mod,
        differences: crate::planning::diff_presets(&base_text, &overlay_entries),
    });
}

fn deployed_target(
    game_root: &Path,
    profile: &str,
    mods: &[IndexedMod],
    target: &str,
) -> Result<DeployedTarget, AppError>
{
    let index = profile_content_index(game_root, profile, mods)?;
    let Some(entry) = index
        .entries
        .iter()
        .find(|entry| entry.target.eq_ignore_ascii_case(target))
    else
    {
        return Err(AppError::Usage(format!(
            "no content target `{target}` in profile {profile}"
        )));
    };
    let Some(base_mod) = entry.deployed_winner().map(str::to_string) else
    {
        return Err(AppError::Usage(format!(
            "the profile's winner rules disagree about `{target}`, so a run copies no \
             provider's file; settle its winner first"
        )));
    };
    return Ok(DeployedTarget {
        providers: entry.providers.clone(),
        base_mod,
    });
}

/// One pick's contribution in a profile mix plan.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetProfileMixPickReport
{
    pub(crate) overlay_mod: String,
    pub(crate) operations: usize,
    pub(crate) unmatched_keys: Vec<String>,
    pub(crate) unmatched_selectors: Vec<String>,
}

/// The outcome of a multi-provider remix of one deployed config.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetProfileMixPlan
{
    pub(crate) profile: String,
    pub(crate) target: String,
    pub(crate) base_mod: String,
    pub(crate) picks: Vec<PresetProfileMixPickReport>,
    pub(crate) operations: usize,
    pub(crate) applied: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MixProfilePresetPlanRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    pub(crate) target: &'a str,
    pub(crate) picks: &'a [PresetMixPlanPick],
    pub(crate) dry_run: bool,
}

/// Resolve the losing provider a mix or diff reads from: a named one, or the
/// nearest loser in load order. The winner is refused as an overlay because it
/// is already the file a run deploys.
fn resolve_overlay_provider(
    deployed: &DeployedTarget,
    target: &str,
    overlay_mod: Option<&str>,
) -> Result<String, AppError>
{
    let providers = &deployed.providers;
    let base_mod = &deployed.base_mod;
    let resolved = match overlay_mod
    {
        Some(wanted) =>
        {
            let Some(found) = providers
                .iter()
                .find(|id| id.eq_ignore_ascii_case(wanted))
                .cloned()
            else
            {
                return Err(AppError::Usage(format!(
                    "`{wanted}` does not provide `{target}` (providers: {})",
                    providers.join(", ")
                )));
            };
            found
        }
        None =>
        {
            let Some(found) = providers
                .iter()
                .rev()
                .find(|id| !id.eq_ignore_ascii_case(base_mod))
                .cloned()
            else
            {
                return Err(AppError::Usage(format!(
                    "`{target}` has only one provider; name another with --from"
                )));
            };
            found
        }
    };
    if base_mod.eq_ignore_ascii_case(&resolved)
    {
        return Err(AppError::Usage(format!(
            "`{resolved}` is the winner for `{target}`; name a losing provider as the overlay"
        )));
    }
    return Ok(resolved);
}

fn record_preset_patch(
    game_root: &Path,
    profile: &str,
    target: &str,
    patch: &LinePatch,
) -> Result<(), AppError>
{
    add_profile_patch(AddProfilePatch {
        game_root,
        profile_name: profile,
        target,
        operation: "set-key",
        match_text: None,
        line: None,
        key: patch.key.as_deref(),
        value: patch.value.as_deref(),
        section: patch.section.as_deref(),
    })?;
    return Ok(());
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PresetProfileDiffRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    pub(crate) target: &'a str,
    /// The losing provider to compare against; the nearest loser when absent.
    pub(crate) overlay_mod: Option<&'a str>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetProfileDifference
{
    pub(crate) target: String,
    /// The provider whose file the run writes (the profile winner).
    pub(crate) base_mod: String,
    pub(crate) overlay_mod: String,
    pub(crate) differences: Vec<crate::planning::PresetDifference>,
}

/// The text a run deploys for `target`: the winner's file with the profile's
/// patches for it applied, as a run applies them. A mix or diff compares the
/// overlay against this, not the file as shipped, so a setting the profile
/// already patched is judged by the value the run writes.
fn deployed_text(
    game_root: &Path,
    profile: &str,
    target: &str,
    base_source: &Path,
) -> Result<String, AppError>
{
    use crate::workspace::profile_patch::profile_patch_operations;
    let shipped = read_preset_document(base_source)?.text;
    let profile_json = read_profile_json(
        &state_directory(game_root)
            .join("profiles")
            .join(format!("{profile}.json")),
    )?;
    let operations = profile_patch_operations(&profile_json.extra, target)?;
    return Ok(apply_line_patches(&shipped, &operations).text);
}

fn source_for(
    by_id: &BTreeMap<String, &IndexedMod>,
    mod_id: &str,
    target: &str,
) -> Result<std::path::PathBuf, AppError>
{
    let Some(indexed) = by_id.get(&mod_id.to_ascii_lowercase()) else {
        return Err(AppError::Usage(format!("mod `{mod_id}` is not enabled")));
    };
    let Some(source) = locate_source_for_target(indexed, target) else {
        return Err(AppError::Usage(format!(
            "`{mod_id}` no longer provides a source file for `{target}`"
        )));
    };
    return Ok(source);
}
#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::{state_directory, unix_now};
    use std::fs;

#[test]
    fn a_profile_mix_starts_from_the_file_the_winner_rule_deploys()
    {
        // The base was always the last provider in load order, so with a
        // winner rule the mix and diff read the file the run does not deploy,
        // and refused the real loser as "the winner".
        let root = claimed_fixture("winner");

        let difference = diff_profile_preset(PresetProfileDiffRequest {
            game_root: &root,
            profile: "p",
            target: "data/a.ini",
            overlay_mod: None,
        })
        .fixture("diff");
        assert_eq!(difference.base_mod, "early");
        assert_eq!(difference.overlay_mod, "late");

        let mix = mix_profile_preset(MixProfilePresetRequest {
            game_root: &root,
            profile: "p",
            target: "data/a.ini",
            overlay_mod: Some("late"),
            selectors: &[],
            dry_run: true,
        })
        .fixture("mix from the losing provider");
        assert_eq!(mix.base_mod, "early");
        assert_eq!(mix.operations, 1, "Owner differs between the two copies");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_profile_mix_compares_against_the_patched_file_a_run_deploys()
    {
        use crate::planning::{apply_line_patches, parse_profile_patches};
        use crate::prelude::{AddProfilePatch, read_profile_json};

        // The mix and diff compared the overlay with the winner's file as
        // shipped, but a run deploys that file with the profile's patches
        // applied. A setting the profile had patched, which the overlay
        // shares with the shipped file, was judged unchanged: taking it from
        // the overlay recorded nothing and the run kept the patched value.
        let root = claimed_fixture("patched");
        let state = state_directory(&root);
        let overlay = state.join("library").join("late").join("source").join("payload").join("a.ini");
        fs::write(&overlay, "Owner=early\n").fixture("the overlay shares the shipped value");
        add_profile_patch(AddProfilePatch {
            game_root: &root,
            profile_name: "p",
            target: "data/a.ini",
            operation: "set-key",
            match_text: None,
            line: None,
            key: Some("Owner"),
            value: Some("mine"),
            section: None,
        })
        .fixture("patch the deployed value");

        let difference = diff_profile_preset(PresetProfileDiffRequest {
            game_root: &root,
            profile: "p",
            target: "data/a.ini",
            overlay_mod: Some("late"),
        })
        .fixture("diff");
        assert_eq!(difference.differences.len(), 1, "{:?}", difference.differences);
        let mix = mix_profile_preset(MixProfilePresetRequest {
            game_root: &root,
            profile: "p",
            target: "data/a.ini",
            overlay_mod: Some("late"),
            selectors: &[],
            dry_run: false,
        })
        .fixture("mix");
        assert_eq!(mix.operations, 1, "Owner is taken from the overlay");

        let profile = read_profile_json(&state.join("profiles").join("p.json")).fixture("profile");
        let operations = parse_profile_patches(&profile.extra).fixture("patches").remove("data/a.ini").fixture("target");
        let deployed = apply_line_patches("Owner=early\n", &operations).text;
        assert_eq!(deployed, "Owner=early\n", "the run deploys the overlay's value");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

        /// Two mods shipping `data/a.ini`; the profile's winner rule makes the
    /// earlier one, `early`, the provider a run deploys.
    fn claimed_fixture(name: &str) -> std::path::PathBuf
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-preset-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut entries = Vec::new();
        for (index, id) in ["early", "late"].into_iter().enumerate()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("payload")).fixture("create fixture");
            fs::write(source.join("payload").join("a.ini"), format!("Owner={id}\n"))
                .fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("config folder")).fixture("create fixture");
            fs::write(
                &config,
                serde_json::json!({
                    "version": 1,
                    "id": id,
                    "package": "x",
                    "source_root": source.display().to_string(),
                    "enabled": true,
                    "install_roots": [{"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
                })
                .to_string(),
            )
            .fixture("write fixture");
            entries.push(serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": BASE_LOAD_ORDER * (index as i32 + 1),
                "config": config.display().to_string()
            }));
        }
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": entries,
                "winners": {"data/a.ini": "early"}
            })
            .to_string(),
        )
        .fixture("write fixture");
        return root;
    }
}
