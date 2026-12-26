//! Files two or more enabled mods copy to one target: who wins, what each copy differs in, and the load-order actions behind them.

use super::{Serialize, Path, BTreeMap, AppError, state_directory, read_profile_json, indexed_mods, build_content_index, is_winner_pattern_match, ContentEntry, WinnerClaims, winner_claims, is_runtime_layer_file, is_readme_name, is_legal_document_name, is_system_metadata_name, suggest_step_choices, collect_cross_kind_collisions, collect_bootstrap_collisions, CrossKindCollision, BootstrapCollision, StepSuggestionReport, RuleClear, set_profile_mod_order_list, MIN_PROVIDERS_FOR_CONFLICT, LineAt, IndexedMod, locate_source_for_target, config_lines_unique_to, lines_unique_to, fs, read_text_keeping_lines, Explanation, BTreeSet, pair_lines_by_key, key_value_of_line};

mod winner_overrides;
mod target_classification;
mod shadowed_mods;
mod mod_summary;
mod copy_preference;
mod difference_report;
mod provider_differences;
mod patch_templates;

pub(crate) use self::winner_overrides::profile_winner_map;
pub(crate) use self::winner_overrides::pick_effective_winner;
pub(super) use self::winner_overrides::effective_rule_claim;
pub(crate) use self::winner_overrides::idle_winner_rules;
pub(crate) use self::winner_overrides::winner_override_problems;
pub(crate) use self::target_classification::{decided_target_protection, protected_target_kind, protected_target_kind_for_context};
pub(crate) use self::target_classification::is_documentation_target;
pub(crate) use self::shadowed_mods::ShadowedMod;
pub(super) use self::shadowed_mods::shadowed_mods;
pub(crate) use self::mod_summary::collect_mod_conflict_summary;
pub(crate) use self::mod_summary::ModConflictReport;
#[cfg(test)]
pub(super) use self::mod_summary::{summarize_conflict_pairs, summarize_step_suggestions, summarize_conflicts};
pub(crate) use self::copy_preference::ConflictPreference;
pub(crate) use self::copy_preference::pair_winners;
pub(crate) use self::copy_preference::prefer_conflict_copy;
pub(crate) use self::difference_report::ConflictDifferenceReport;
pub(crate) use self::difference_report::collect_conflict_differences;
#[cfg(test)]
pub(super) use self::difference_report::is_all_copies_identical;
pub(crate) use self::provider_differences::ProviderDifference;
pub(super) use self::provider_differences::provider_differences;
pub(crate) use self::provider_differences::is_config_conflict_target;
pub(crate) use self::patch_templates::losing_differences_for_mod;
pub(crate) use self::patch_templates::patch_template_for_target;
pub(crate) use self::patch_templates::single_value_patch_document;

/// How many differing files a finding lists before truncating evidence.
pub(super) const CONFLICT_EVIDENCE_LIMIT: usize = 5;

/// One target claimed by more than one enabled mod, with the winner.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileConflict
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The mod that materializes the file, after `winners` overrides. Empty when
    /// a winner override suppresses every copy.
    pub(crate) winner: String,
    /// The profile `winners` override that decided this target, when one applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) winner_override: Option<String>,
    /// The package conflict strategy that chose the winner, when load order
    /// did not and no override applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) decided_by: Option<String>,
    /// A shared file an ordinary run never copies (`runtime-layer` executable or
    /// loader, `save` data). The choice belongs to the user, outside the
    /// manager, so this is not an overwrite any run performs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) protected: Option<String>,
    /// Documentation-only target (readme, licence, changelog): a run copies one
    /// copy, but nothing functional is overridden and load order cannot matter.
    #[serde(skip_serializing_if = "is_false_flag")]
    pub(crate) documentation: bool,
    pub(crate) mergeable: bool,
}

pub(super) fn is_false_flag(value: &bool) -> bool
{
    return !*value;
}

/// Group conflicted content targets by the adapter's declared asset family.
/// This is the asset layer of the conflict hierarchy: two mods replacing the
/// same texture are still one file conflict, but the grouping answers "how many
/// texture/model assets are contested" without game-specific branches here.
pub(crate) fn group_conflicts_by_asset_family(
    context: &crate::game::GameContext,
    conflicts: &[ProfileConflict],
) -> BTreeMap<String, Vec<String>>
{
    if context.compatibility().is_none()
    {
        return BTreeMap::new();
    }
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for conflict in conflicts
    {
        let extension = conflict
            .target
            .rsplit_once('.')
            .map(|(_, extension)| extension)
            .unwrap_or_default();
        if let Some(family) = context.asset_family(extension)
        {
            groups
                .entry(family.to_string())
                .or_default()
                .push(conflict.target.clone());
        }
    }
    return groups;
}

/// The whole profile conflict picture from one content scan: the shared targets
/// and the mods that contribute nothing because every target they provide is
/// won elsewhere.
#[derive(Clone, Debug)]
pub(crate) struct ProfileConflictReport
{
    pub(crate) conflicts: Vec<ProfileConflict>,
    pub(crate) shadowed: Vec<ShadowedMod>,
}

/// Files two or more enabled mods share. Used by preflight so a run reports
/// what it will land before copying anything; identity (byte-identical copies)
/// is proven separately by `conflicts --diff`. A shared target a run never
/// copies (the game executable, a loader DLL, save data) is kept in the list
/// with its `protected` kind instead of being counted as a copied conflict.
pub(crate) fn collect_profile_conflicts(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<ProfileConflict>, AppError>
{
    return Ok(collect_profile_conflict_report(game_root, profile_name)?.conflicts);
}

pub(crate) fn collect_profile_conflict_report(
    game_root: &Path,
    profile_name: &str,
) -> Result<ProfileConflictReport, AppError>
{
    let content = crate::planning::resolve_profile_content(game_root, profile_name)?;
    let context = crate::game::GameContext::resolve(game_root);
    let mut conflicts = shared_target_conflicts(&context, &content.index.entries, &content.winners);
    for conflict in &mut conflicts
    {
        if let Some(mergeable) = content.mergeable.get(&conflict.target)
        {
            conflict.mergeable = *mergeable;
        }
        if content.winners.strategy_winner(&conflict.target).is_some()
        {
            conflict.decided_by.clone_from(&content.conflict_strategy);
        }
    }
    conflicts.sort_by(|left, right| left.target.cmp(&right.target));
    let shadowed = shadowed_mods(&content.index.entries, Some(&context));
    return Ok(ProfileConflictReport {
        conflicts,
        shadowed,
    });
}

/// Every target more than one mod provides, with the winner the claims on
/// `entries` give it. `winners` are the claims those entries carry.
pub(crate) fn shared_target_conflicts(
    context: &crate::game::GameContext,
    entries: &[ContentEntry],
    winners: &WinnerClaims,
) -> Vec<ProfileConflict>
{
    return entries
        .iter()
        .filter(|entry| return entry.providers.len() >= MIN_PROVIDERS_FOR_CONFLICT)
        .map(|entry| {
            return ProfileConflict {
                target: entry.target.clone(),
                providers: entry.providers.clone(),
                winner: entry.winner().to_string(),
                winner_override: effective_rule_claim(winners, entry),
                decided_by: None,
                protected: protected_target_kind_for_context(Some(context), &entry.target),
                documentation: is_documentation_target(&entry.target),
                mergeable: context.has_game_resource_file_merge(&entry.target),
            };
        })
        .collect();
}

/// Preflight warnings for shared files: what a run would overwrite, and what it
/// can never copy because it is runtime or save data the user installs by hand.
/// Warnings reported by package-declared `analyze_conflict` executable plugins.
pub(crate) fn conflict_plugin_warnings(
    game_root: &Path,
    conflicts: &[ProfileConflict],
) -> Vec<String>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Vec::new();
    };
    return conflict_plugin_warnings_with(&spec.plugins, game_root, conflicts);
}

fn conflict_plugin_warnings_with(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    conflicts: &[ProfileConflict],
) -> Vec<String>
{
    let Ok(conflicts_value) = serde_json::to_value(conflicts) else
    {
        return Vec::new();
    };
    let mut warnings = Vec::new();
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::AnalyzeConflict)
        {
            continue;
        }
        let response = match crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::AnalyzeConflict.id(),
            &serde_json::json!({ "conflicts": conflicts_value }),
        )
        {
            Ok(response) => response,
            Err(error) =>
            {
                crate::logging::log_warn!(
                    "conflict analysis plugin `{}` failed: {error}",
                    plugin.id
                );
                continue;
            }
        };
        let Some(entries) = response.get("warnings").and_then(serde_json::Value::as_array) else
        {
            crate::logging::log_warn!(
                "conflict analysis plugin `{}` returned no warnings list",
                plugin.id
            );
            continue;
        };
        for entry in entries
        {
            if let Some(text) = entry.as_str()
            {
                warnings.push(text.to_string());
            }
        }
    }
    return warnings;
}

pub(crate) fn file_conflict_warnings(conflicts: &[ProfileConflict]) -> Vec<String>
{
    let mut warnings = Vec::new();
    let copied: Vec<&ProfileConflict> = conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_none() && !conflict.documentation)
        .collect();
    if !copied.is_empty()
    {
        let sample: Vec<String> = copied
            .iter()
            .take(CONFLICT_EVIDENCE_LIMIT)
            .map(|conflict| match conflict.winner.as_str() {
                "" => format!("{} (winner undecided)", conflict.target),
                winner => format!("{} (winner {winner})", conflict.target),
            })
            .collect();
        warnings.push(format!(
            "{} file(s) are shared by more than one mod; the later-loaded copy lands. `conflicts --diff` shows line differences and separates byte-identical copies, `explain <file>` shows winners, and `conflicts --by-mod` shows each mod's win/loss counts. Examples: {}",
            copied.len(),
            sample.join(", ")
        ));
    }
    let protected: Vec<&ProfileConflict> = conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_some())
        .collect();
    if !protected.is_empty()
    {
        let sample: Vec<&str> = protected
            .iter()
            .take(CONFLICT_EVIDENCE_LIMIT)
            .map(|conflict| conflict.target.as_str())
            .collect();
        warnings.push(format!(
            "{} shared target(s) are runtime or save files a run never copies; install one by hand if wanted. Examples: {}",
            protected.len(),
            sample.join(", ")
        ));
    }
    return warnings;
}

#[cfg(test)]
mod plugin_tests
{
    use super::*;

    #[test]
    fn a_package_conflict_plugin_contributes_preflight_warnings()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-conflict-plugin-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        let response = r#"{"warnings":["plugin conflict warning"]}"#;
        let escaped = response.replace('"', "\\\"");
        let wasm_text = format!(
            r#"(module
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (data (i32.const 0) "{escaped}")
                (func (export "run") (param i32 i32) (result i64)
                    (i64.const {})))"#,
            response.len()
        );
        let module_path = root.join("conflicts.wasm");
        std::fs::write(
            &module_path,
            wat::parse_str(&wasm_text).expect("compile plugin module"),
        )
        .expect("write plugin module");
        let plugin = crate::capabilities::package_store::ExternalPluginSpec {
            id: crate::prelude::CodecId::parse("seventh.conflicts").expect("plugin id"),
            module: "plugins/conflicts.wasm".to_string(),
            contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
            operations: vec!["analyze_conflict".to_string()],
            module_path,
        };
        let conflict = ProfileConflict {
            target: "shared/file.txt".to_string(),
            providers: vec!["a".to_string(), "b".to_string()],
            winner: "a".to_string(),
            winner_override: None,
            decided_by: None,
            protected: None,
            documentation: false,
            mergeable: false,
        };
        let warnings = conflict_plugin_warnings_with(&[plugin], &root, &[conflict]);
        assert_eq!(warnings, vec!["plugin conflict warning".to_string()]);
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }
}
