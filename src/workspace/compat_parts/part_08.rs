
fn profile_ids(game_root: &Path, profile_name: &str) -> Result<BTreeSet<String>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    // The mods a run deploys; an unreadable mod.json is kept (preflight
    // reports it separately), one the run skips is not.
    return Ok(profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .filter(|entry| {
            read_mod_config_json(&entry.config)
                .map(|config| crate::planning::is_mod_config_deployable(&config))
                .unwrap_or(true)
        })
        .map(|entry| entry.id.clone())
        .collect());
}

/// Every game-relative path a run of the profile deploys, lowercased, for a
/// check that asks whether the run itself puts a file in place.
pub(crate) fn profile_run_targets(game_root: &Path, profile_name: &str) -> Result<BTreeSet<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    return Ok(index.entries.iter().map(|entry| entry.target.to_ascii_lowercase()).collect());
}

fn indexed_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    profile.mods.retain(|entry| entry.enabled);
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let skip_files = crate::planning::profile_skip_files(&profile);
    let mut indexed = Vec::new();
    for entry in profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        // A mod the run skips copies nothing: it is no provider and no winner.
        if !crate::planning::is_mod_config_deployable(&config)
        {
            continue;
        }
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        indexed.push(IndexedMod {
            id: config.id,
            skip_files: skip_files.clone(),
            source_root,
            roots,
        });
    }
    return Ok(indexed);
}

fn modloader_folder_for_target(target: &str) -> Option<String>
{
    let mut segments = target.split('/');
    if !segments.next()?.eq_ignore_ascii_case("modloader")
    {
        return None;
    }
    let folder = segments.next()?;
    if folder.is_empty() || folder.starts_with('.')
    {
        return None;
    }
    return Some(folder.to_string());
}

#[cfg(test)]
mod patch_template_tests
{
    use super::*;

    #[test]
    fn patch_template_keeps_the_losing_providers_values()
    {
        let differences = vec![
            ProviderDifference {
                mod_id: "winner".to_string(),
                role: "winner".to_string(),
                source: None,
                comparison: "text".to_string(),
                winner_lines: Vec::new(),
                loser_lines: Vec::new(),
            },
            ProviderDifference {
                mod_id: "loser".to_string(),
                role: "loser".to_string(),
                source: None,
                comparison: "text".to_string(),
                winner_lines: vec![
                    LineAt {
                        line: SAMPLE_FIRST_MATCHING_LINE,
                        text: "APC 13000 4.5".to_string(),
                        section: None,
                        ambiguous_key: false,
                    },
                    LineAt {
                        line: SAMPLE_NEXT_MATCHING_LINE,
                        text: "Volume=0.5".to_string(),
                        section: Some("Handling".to_string()),
                        ambiguous_key: false,
                    },
                ],
                loser_lines: vec![
                    LineAt {
                        line: SAMPLE_FIRST_MATCHING_LINE,
                        text: "APC 13000 2.5".to_string(),
                        section: None,
                        ambiguous_key: false,
                    },
                    LineAt {
                        line: SAMPLE_NEXT_MATCHING_LINE,
                        text: "Volume=0.8".to_string(),
                        section: Some("Handling".to_string()),
                        ambiguous_key: false,
                    },
                ],
            },
        ];
        let document = patch_template_for_target("data/x.dat", &differences);
        let operations = document["patches"]["data/x.dat"]
            .as_array()
            .fixture("operations array");
        assert_eq!(operations.len(), SAMPLE_FILE_COUNT);
        assert!(operations.iter().any(|operation| {
            operation["key"] == "APC" && operation["value"] == "13000 2.5"
        }));
        assert!(operations.iter().any(|operation| {
            operation["key"] == "Volume" && operation["value"] == "0.8"
        }));
        assert!(
            operations.iter().any(|operation| {
                operation["key"] == "Volume" && operation["section"] == "Handling"
            }),
            "a sectioned setting keeps its section so the patch cannot rewrite every copy: {operations:?}"
        );
        assert!(operations
            .iter()
            .all(|operation| operation["op"] == "set-key"));
    }
}

#[cfg(test)]
mod losing_difference_tests
{
    use super::*;

    fn difference_text(mod_id: &str, role: &str) -> ProviderDifference
    {
        return ProviderDifference {
            mod_id: mod_id.to_string(),
            role: role.to_string(),
            source: None,
            comparison: "text".to_string(),
            winner_lines: Vec::new(),
            loser_lines: Vec::new(),
        };
    }

    #[test]
    fn losing_differences_are_the_requested_mods_loser_entries()
    {
        let explanation = Explanation {
            query: "settings.ini".to_string(),
            profile: "p".to_string(),
            external_matches: Vec::new(),
            cross_kind: Vec::new(),
            bootstrap_matches: Vec::new(),
            modloader_conflicts: Vec::new(),
            modloader_ignored: Vec::new(),
            matches: vec![ExplainedTarget {
                target: "modloader/shared/settings.ini".to_string(),
                category: "Config".to_string(),
                providers: Vec::new(),
                winner: "b".to_string(),
                winner_override: None,
                protected: None,
                documentation: false,
                mergeable: false,
                differences: vec![
                    difference_text("b", "winner"),
                    difference_text("a", "loser"),
                    difference_text("c", "loser"),
                ],
            }],
        };
        let differences = losing_differences_for_mod(
            &explanation,
            "a",
            "MODLOADER/SHARED/SETTINGS.INI",
        );
        assert_eq!(differences.len(), 1);
        assert_eq!(differences[0].mod_id, "a");
        let winner_differences =
            losing_differences_for_mod(&explanation, "b", "modloader/shared/settings.ini");
        assert!(winner_differences.is_empty(), "the winner is not a loser");
    }
}

#[cfg(test)]
mod single_value_patch_tests
{
    use super::*;

    #[test]
    fn a_single_value_patch_is_a_valid_set_key_document()
    {
        let document = single_value_patch_document(
            "modloader/shared/settings.ini",
            "quality",
            "2",
            Some("GENERAL"),
        );
        let extra: BTreeMap<String, serde_json::Value> = document
            .as_object()
            .map(|object| {
                object
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let patches = parse_profile_patches(&extra).fixture("parses as profile patches");
        assert!(patches.contains_key("modloader/shared/settings.ini"));
        let operation = &document["patches"]["modloader/shared/settings.ini"][0];
        assert_eq!(operation["op"], "set-key");
        assert_eq!(operation["key"], "quality");
        assert_eq!(operation["value"], "2");
        assert_eq!(
            operation["section"], "GENERAL",
            "a sectioned line keeps its section in the patch"
        );
    }
}

#[cfg(test)]
mod manual_step_collision_tests
{
    use super::*;

    fn payload_shape(path: &str, tool: &str) -> ManualPayload
    {
        return ManualPayload {
            path: path.to_string(),
            tool: tool.to_string(),
            reason: String::new(),
            readme_evidence: None,
            choice_group: None,
        };
    }

    #[test]
    fn shared_external_tool_paths_collide_after_normalization()
    {
        let first = vec![payload_shape("Update\\Update.rpf/common/data/x.ymt", "OpenIV")];
        let second = vec![payload_shape("update/update.rpf/common/data/x.ymt", "OpenIV")];
        let mods = vec![
            ("beta".to_string(), second.as_slice()),
            ("alpha".to_string(), first.as_slice()),
        ];
        let collisions = manual_step_collisions_from(&mods);
        assert_eq!(collisions.len(), 1);
        assert_eq!(
            collisions[0].path.to_ascii_lowercase(),
            "update/update.rpf/common/data/x.ymt"
        );
        assert_eq!(
            collisions[0].providers,
            vec!["alpha".to_string(), "beta".to_string()]
        );
    }

    #[test]
    fn uninstall_and_save_steps_never_collide()
    {
        let first = vec![
            payload_shape("Uninstaller.oiv", "uninstall"),
            payload_shape("save.ini", "game saves"),
            payload_shape("same.dll", "manual placement"),
        ];
        let second = vec![
            payload_shape("Uninstaller.oiv", "uninstall"),
            payload_shape("save.ini", "game saves"),
        ];
        let mods = vec![
            ("alpha".to_string(), first.as_slice()),
            ("beta".to_string(), second.as_slice()),
        ];
        assert!(
            manual_step_collisions_from(&mods).is_empty(),
            "removal and save steps are alternatives, not shared targets"
        );
    }
}

#[cfg(test)]
mod manual_step_target_tests
{
    use super::*;

    #[test]
    fn shared_install_targets_are_reported_once_per_mod()
    {
        let per_mod = vec![
            (
                "alpha".to_string(),
                vec![
                    "update/update.rpf::common/data/ai/weapons.meta".to_string(),
                    "Update/Update.rpf::common/data/ai/weapons.meta".to_string(),
                ],
            ),
            (
                "beta".to_string(),
                vec![
                    "update/update.rpf::common/data/ai/weapons.meta".to_string(),
                    "common.rpf::data/pedhealth.meta".to_string(),
                ],
            ),
        ];
        let shared = manual_step_targets_from(&per_mod, SingleProviderFilter::SharedOnly);
        assert_eq!(shared.len(), 1);
        let everything = manual_step_targets_from(&per_mod, SingleProviderFilter::Include);
        assert_eq!(everything.len(), SAMPLE_FILE_COUNT);
        assert_eq!(shared.len(), 1);
        assert_eq!(
            shared[0].providers,
            vec!["alpha".to_string(), "beta".to_string()]
        );
        assert!(shared[0]
            .target
            .to_ascii_lowercase()
            .starts_with("update/update.rpf::"));
    }


    #[test]
    fn step_suggestions_pick_the_load_order_latest_provider()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-step-suggest-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture");
        let mut configs = Vec::new();
        for (id, model) in step_suggestions_pick_the_load_order_latest_provider_cases()
        {
            let source = root.join("sources").join(id);
            let package = source.join("pkg.oiv");
            fs::create_dir_all(&package).fixture("create fixture");
            let assembly = format!(
                "<package><content><archive path=\"update/update.rpf\"><add source=\"{model}\">common/data/shared.meta</add></archive></content></package>"
            );
            fs::write(package.join("assembly.xml"), assembly).fixture("write fixture");
            let config = state_directory(&root)
                .join("mods")
                .join(id)
                .join("mod.json");
            fs::create_dir_all(config.parent().fixture("config dir")).fixture("create mod dir");
            fs::write(
                &config,
                serde_json::json!({
                    "version": 1,
                    "id": id,
                    "package": package.display().to_string(),
                    "source_root": source.display().to_string(),
                    "enabled": true,
                    "install_roots": [],
                    "manual_payloads": [{
                        "path": "pkg.oiv",
                        "tool": "OpenIV",
                        "reason": "OpenIV package",
                    }]
                })
                .to_string(),
            )
            .fixture("write fixture");
            configs.push(config);
        }
        let profile = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [
                {"id": "alpha", "enabled": true, "load_order": SAMPLE_FIRST_LOAD_ORDER, "config": configs[0].display().to_string()},
                {"id": "beta", "enabled": true, "load_order": SAMPLE_NEXT_LOAD_ORDER, "config": configs[1].display().to_string()},
            ]
        });
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(
            profiles.join("p.json"),
            serde_json::to_string_pretty(&profile).fixture("serialize profile"),
        )
        .fixture("write fixture");

        let report = suggest_step_choices(&root, "p").fixture("suggest");
        assert_eq!(report.shared, 1);
        assert_eq!(report.undecided, 1);
        assert_eq!(report.suggestions[0].suggested, "beta");

        let recorded =
            apply_step_suggestions(&root, "p", &report.suggestions).fixture("apply suggestions");
        assert_eq!(recorded, 1);
        let after = suggest_step_choices(&root, "p").fixture("suggest again");
        assert_eq!(after.undecided, 0);
        let decided = collect_manual_step_targets(&root, "p").fixture("read targets");
        assert_eq!(decided.targets[0].chosen.as_deref(), Some("beta"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `step_suggestions_pick_the_load_order_latest_provider`, declared apart from the logic that reads them.
    fn step_suggestions_pick_the_load_order_latest_provider_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("alpha", "alpha.meta"), ("beta", "beta.meta")];
    }
    #[test]
    fn stale_step_choices_are_reported()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-stale-choices-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        let mut choices = serde_json::Map::new();
        choices.insert(
            "update/update.rpf::gone.meta".to_string(),
            serde_json::Value::String("alpha".to_string()),
        );
        profile.extra.insert(
            "step_choices".to_string(),
            serde_json::Value::Object(choices),
        );
        write_profile_json(&root, &profile).fixture("write fixture");
        let problems = stale_step_choices(&root, "p").fixture("check choices");
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("names no shared external-tool target"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn recorded_choices_attach_case_insensitively()
    {
        let mut targets = vec![ManualStepTarget {
            target: "update/update.rpf::common/data/ai/weapons.meta".to_string(),
            providers: vec!["alpha".to_string(), "beta".to_string()],
            chosen: None,
        }];
        let mut choices = BTreeMap::new();
        choices.insert(
            "UPDATE/UPDATE.RPF::COMMON/DATA/AI/WEAPONS.META".to_string(),
            "beta".to_string(),
        );
        apply_step_choices(&mut targets, &choices);
        assert_eq!(targets[0].chosen.as_deref(), Some("beta"));
    }
}
