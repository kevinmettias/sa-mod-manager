
#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;

    #[test]
    fn compose_never_writes_into_the_game_folder()
    {
        use crate::prelude::unix_now;

        // The output was refused only when its path equalled the game root's
        // spelling exactly. The root written another way (`game/sub/..`, or
        // in another case on Windows) passed and the picked files were
        // copied over the game's own with no journal; the manager state in
        // another case passed too, and so did a folder inside a source mod,
        // which compose promises never to edit.
        let stamp = format!("{}-{}", std::process::id(), unix_now());
        let root = std::env::temp_dir().join(format!("sa-mod-manager-compose-inside-{stamp}"));
        let source = std::env::temp_dir().join(format!("sa-mod-manager-compose-inside-src-{stamp}"));
        let state = state_directory(&root);
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("a.ini"), "Owner=mod\n").fixture("write fixture");
        let config = state.join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config folder")).fixture("create fixture");
        fs::write(
            &config,
            serde_json::json!({
                "version": 1,
                "id": "m",
                "package": "x",
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [{"source": "payload", "target": "data", "kind": "direct", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [{"id": "m", "enabled": true, "load_order": BASE_LOAD_ORDER, "config": config.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        let compose = |output: PathBuf| {
            return compose_package(
                &root,
                &ComposeOptions {
                    profile: "p".to_string(),
                    output,
                    picks: vec![ComposePick {
                        pattern: "data/a.ini".to_string(),
                        family: None,
                        from: None,
                        skip: Vec::new(),
                    }],
                    skips: Vec::new(),
                    dry_run: true,
                },
            );
        };
        for output in refused_compose_outputs(&root, &source)
        {
            let error = compose(output.clone()).expect_err("an output that overlaps the game, state or a source is refused");
            assert!(error.to_string().contains("choose a folder"), "{}: {error}", output.display());
        }
        // A folder of its own inside the game folder stays a valid output.
        let report = compose(root.join("remix")).fixture("compose into a new game subfolder");
        assert_eq!(report.files.len(), 1);
        fs::remove_dir_all(&root).fixture("remove fixture");
        fs::remove_dir_all(&source).fixture("remove fixture");
    }

/// The output folders the fixture tries to compose into: game, state and a
/// source mod, including the differently spelled and differently cased forms.
fn refused_compose_outputs(root: &Path, source: &Path) -> Vec<PathBuf>
{
    let mut refused = vec![root.join("data").join(".."), source.join("remix")];
    if cfg!(windows)
    {
        refused.push(PathBuf::from(root.display().to_string().to_uppercase()));
        refused.push(root.join(".SA-MOD-MANAGER").join("remix"));
    }
    return refused;
}

    #[test]
    fn compose_takes_the_file_the_winner_rule_deploys()
    {
        use crate::prelude::unix_now;

        // Without --from, compose took the last provider in load order, so
        // under a winner rule it packaged a file the profile never deploys.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-compose-winner-{}-{}",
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

        let report = compose_package(
            &root,
            &ComposeOptions {
                profile: "p".to_string(),
                output: std::env::temp_dir().join("sa-mod-manager-compose-winner-unused"),
                picks: vec![ComposePick {
                    pattern: "data/a.ini".to_string(),
                    family: None,
                    from: None,
                    skip: Vec::new(),
                }],
                skips: Vec::new(),
                dry_run: true,
            },
        )
        .fixture("compose");

        assert_eq!(report.files.len(), 1);
        assert_eq!(report.files[0].mod_id, "early");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_the_run_skips_provides_no_config()
    {
        use crate::prelude::unix_now;
        use std::env;

        // A mod still awaiting review (or disabled in its own mod.json) copies
        // nothing, but the config list counted it as a provider, and as the
        // winner whose settings were read, when it came last.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-compose-deploys-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut entries = Vec::new();
        for (index, (id, review)) in [("early", "auto"), ("late", "needs-review")].into_iter().enumerate()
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
                    "review": review,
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
            serde_json::json!({"version": 1, "name": "p", "mods": entries}).to_string(),
        )
        .fixture("write fixture");

        let configs = list_profile_configs(
            &root,
            "p",
            ConfigFilter {
                pattern: None,
                from_mod: None,
            },
        )
        .fixture("configs");

        assert_eq!(configs.len(), 1);
        assert_eq!(configs[0].providers, vec!["early".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_plan_round_trips_through_its_document()
    {
        let picks = vec![
            ComposePick {
                pattern: "models/txd/*.txd".to_string(),
                family: None,
                from: Some("alpha".to_string()),
                skip: vec!["*_n.txd".to_string()],
            },
            ComposePick {
                pattern: String::new(),
                family: Some("texture".to_string()),
                from: None,
                skip: Vec::new(),
            },
        ];
        let document = compose_plan_document(&picks);
        let plan: ComposePlanFile = serde_json::from_value(document).fixture("plan parses");
        assert_eq!(plan.version, COMPOSE_PLAN_VERSION);
        let mut round_tripped = Vec::new();
        for (index, pick) in plan.picks.into_iter().enumerate()
        {
            round_tripped.push(plan_pick_to_compose(index, pick).fixture("valid pick"));
        }
        assert_eq!(round_tripped.len(), SAMPLE_COUNT);
        assert_eq!(round_tripped[0].pattern, "models/txd/*.txd");
        assert_eq!(round_tripped[0].from.as_deref(), Some("alpha"));
        assert_eq!(round_tripped[0].skip, vec!["*_n.txd".to_string()]);
        assert_eq!(round_tripped[1].family.as_deref(), Some("texture"));
    }

    #[test]
    fn a_compose_command_line_quotes_paths_with_spaces()
    {
        let targets = vec![
            "models/txd/skin.txd".to_string(),
            "Optional Traffic Edits/popcycle.dat".to_string(),
        ];
        let command = compose_command_line(&targets, "alpha", "stress", &[]);
        assert_eq!(
            command,
            "compose <output-dir> --take models/txd/skin.txd --take \"Optional Traffic Edits/popcycle.dat\" --from alpha --profile stress"
        );
        let command = compose_command_line(&targets, "alpha", "stress", &["*_n.txd".to_string()]);
        assert!(command.ends_with("--skip *_n.txd"), "{command}");
    }

    #[test]
    fn a_plan_pick_needs_exactly_one_selector()
    {
        let neither = plan_pick_to_compose(
            0,
            ComposePlanPick {
                take: None,
                family: None,
                from: None,
                skip: Vec::new(),
            },
        );
        assert!(matches!(
            neither,
            Err(AppError::Usage(ref message)) if message.contains("exactly one")
        ));
        let both = plan_pick_to_compose(
            0,
            ComposePlanPick {
                take: Some("a".to_string()),
                family: Some("texture".to_string()),
                from: None,
                skip: Vec::new(),
            },
        );
        assert!(matches!(
            both,
            Err(AppError::Usage(ref message)) if message.contains("exactly one")
        ));
    }
}

/// One content target available to compose from, with its providers.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileAsset
{
    pub(crate) target: String,
    /// In load order; the last provider is the winner.
    pub(crate) providers: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) family: Option<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AssetFilter<'a>
{
    /// Adapter asset family (`texture`, `model`).
    pub(crate) family: Option<&'a str>,
    /// Target name pattern.
    pub(crate) pattern: Option<&'a str>,
    /// Only targets this mod provides.
    pub(crate) from_mod: Option<&'a str>,
}

/// List the profile's content targets (what a run would write), optionally
/// filtered by an adapter asset family, a name pattern and a providing mod —
/// the inventory a user picks assets from before composing.
pub(crate) fn list_profile_assets(
    game_root: &Path,
    profile: &str,
    filter: AssetFilter<'_>,
) -> Result<Vec<ProfileAsset>, AppError>
{
    let family = filter.family;
    let pattern = filter.pattern;
    let from_mod = filter.from_mod;
    let mods = profile_mods(game_root, profile)?;
    let index = build_content_index(&mods);
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    if family.is_some() && adapter.is_none()
    {
        return Err(AppError::Usage(
            "asset families need a detected game install (no adapter found)".to_string(),
        ));
    }
    let mut assets = Vec::new();
    for entry in &index.entries
    {
        let entry_family = adapter
            .and_then(|adapter| target_family(adapter, &entry.target))
            .map(str::to_string);
        if let Some(wanted) = family
            && entry_family.as_deref() != Some(wanted)
        {
            continue;
        }
        if let Some(pattern) = pattern
            && !is_winner_pattern_match(pattern, &entry.target)
        {
            continue;
        }
        if let Some(from_mod) = from_mod
            && !entry
                .providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(from_mod))
        {
            continue;
        }
        assets.push(ProfileAsset {
            target: entry.target.clone(),
            providers: entry.providers.clone(),
            family: entry_family,
        });
    }
    assets.sort_by(|left, right| left.target.cmp(&right.target));
    return Ok(assets);
}
