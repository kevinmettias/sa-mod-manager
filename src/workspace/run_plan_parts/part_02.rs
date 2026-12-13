
/// Split a root's planned files into the ones a run would skip (destination
/// already identical) and the rest, counting the existing destinations the run
/// would back up and replace. Without content checks the list passes through
/// unchanged, so an unverified destination is never claimed identical.
fn classify_plan_destinations(
    plan: &mut RunPlan,
    files: Vec<PathBuf>,
    check: PlanDestinationCheck<'_>,
) -> Vec<PathBuf>
{
    if !check.check_identical
    {
        return files;
    }
    let mut remaining = Vec::with_capacity(files.len());
    for file in files
    {
        let destination = install_root_destination(&file, check.source, check.target_root, if check.single_file { RootShape::SingleFile } else { RootShape::Tree });
        if destination_is_identical(&file, &destination, check.game_root).unwrap_or(false)
        {
            plan.files.identical += 1;
            continue;
        }
        if destination.exists()
        {
            plan.files.existing += 1;
        }
        remaining.push(file);
    }
    return remaining;
}

fn is_paths_equal_ignore_case(left: &Path, right: &Path) -> bool
{
    let left = left.to_string_lossy().replace('\\', "/");
    let right = right.to_string_lossy().replace('\\', "/");
    return left.eq_ignore_ascii_case(&right);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the run plan under judgment is what these name.
    const SAMPLE_TWO: usize = 2;
    const SAMPLE_THREE: usize = 3;

    #[test]
    fn a_file_bound_for_the_managers_own_state_is_never_previewed_as_a_copy()
    {
        // The run never writes into `.sa-mod-manager`; the preview and a VFS
        // mount judge each file by the same decision, so they must not either.
        let skip: Vec<String> = Vec::new();
        let policy = crate::planning::CopyPolicy {
            skip: &skip,
            winners: None,
            winner_provides: None,
            mod_id: "m",
        };
        let game_root = Path::new(r"C:\Games\SA");
        let source = Path::new(r"C:\Library\m\source");
        let check = RunFileCheck {
            policy: &policy,
            game_root,
            source,
            target_relative: Path::new("."),
            single_file: false,
            include_runtime: true,
        };
        let decision = run_file_decision(
            &check,
            &source.join(".SA-Mod-Manager").join("active-profile"),
        )
        .decision;
        assert_eq!(decision, RunFileDecision::ManagerState);
        let ordinary = run_file_decision(&check, &source.join("scripts").join("mod.asi")).decision;
        assert_eq!(ordinary, RunFileDecision::Copy);
    }

    #[test]
    fn identity_roots_are_reported_as_already_present()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-run-plan-identity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(root.join("Mods").join("MyMod")).fixture("create fixture");
        fs::write(root.join("Mods").join("MyMod").join("a.xtbl"), b"x")
            .fixture("write fixture");
        fs::create_dir_all(state.join("mods").join("live")).fixture("create fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("mods").join("live").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"live","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"Mods/MyMod","target":"Mods/MyMod","kind":"direct_managed","enabled":true,"optional":false}}]}}"#,
                root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"live","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                state
                    .join("mods")
                    .join("live")
                    .join("mod.json")
                    .display()
                    .to_string()
                    .replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let plan = collect_run_plan(&root, "p").fixture("plan");
        assert_eq!(plan.files.total, 0);
        assert_eq!(plan.files.already_present, 1);
        assert_eq!(plan.roots[0].files, 0);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn run_plan_counts_files_and_detects_overwrites()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-run-plan-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source_a = state.join("library").join("a").join("source");
        let source_b = state.join("library").join("b").join("source");
        fs::create_dir_all(source_a.join("files")).fixture("create fixture");
        fs::create_dir_all(source_b.join("files")).fixture("create fixture");
        fs::write(source_a.join("files").join("same.cs"), b"a").fixture("write fixture");
        fs::write(source_b.join("files").join("same.cs"), b"b").fixture("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).fixture("create fixture");
        fs::create_dir_all(state.join("mods").join("b")).fixture("create fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"available_options":["1 - High","2 - Low"],"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source_a.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::write(
            state.join("mods").join("b").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"b","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source_b.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\"),
                state.join("mods").join("b").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let plan = collect_run_plan(&root, "p").fixture("plan");
        assert_eq!(plan.files.total, SAMPLE_TWO);
        assert_eq!(plan.roots.len(), SAMPLE_TWO);
        assert_eq!(plan.overwrites.len(), 1);
        assert!(plan.overwrites[0].ends_with("cleo/same.cs"));
        assert_eq!(plan.files.skipped, 0);
        assert_eq!(plan.files.suppressed, 0);
        assert_eq!(
            plan.option_choices.get("a"),
            Some(&vec!["1 - High".to_string(), "2 - Low".to_string()])
        );

        // A skip pattern and a winner override change the preview: the skipped
        // file and the suppressed losing copy are reported, not silently dropped.
        fs::write(source_a.join("files").join("skip.me"), b"skip").fixture("write fixture");
        fs::write(
            state.join("profiles").join("p2.json"),
            format!(
                r#"{{"version":1,"name":"p2","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}],"skip_files":["skip.me"],"winners":{{"CLEO/same.cs":"a"}}}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\"),
                state.join("mods").join("b").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let plan = collect_run_plan(&root, "p2").fixture("plan");
        assert_eq!(plan.files.total, 1);
        assert_eq!(plan.files.skipped, 1);
        assert_eq!(plan.files.suppressed, 1);
        assert!(plan.overwrites.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_root_a_profile_switches_on_is_previewed_as_the_run_deploys_it()
    {
        // A root off in the mod's config and on in this profile is deployed
        // by a run. The resolved roots kept the config's `enabled: false`, so
        // the preview, preflight, doctor and the bootstrap plan, which check
        // it again, left the root out of what they reported.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-run-plan-profile-on-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("a").join("source");
        fs::create_dir_all(source.join("files")).fixture("create fixture");
        fs::write(source.join("files").join("extra.cs"), b"a").fixture("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).fixture("create fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":false,"optional":true}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}","root_overrides":{{"files":true}}}}]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let plan = collect_run_plan(&root, "p").fixture("plan");

        assert_eq!(plan.files.total, 1, "the switched-on root is previewed");
        assert_eq!(plan.roots.len(), 1);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    #[test]
    fn single_file_roots_preview_their_real_destination()
    {
        // Real GTA V shape: a root-level .asi is an install root whose source
        // is one file and whose target is the game root. The plan must report
        // the file it will write, not the game-root directory, or overwrite
        // detection and skip patterns see the wrong path.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-run-plan-single-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        for (id, name) in single_file_roots_preview_their_real_destination_cases()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(&source).fixture("create fixture");
            fs::write(source.join(name), b"plugin").fixture("write fixture");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            fs::write(
                state.join("mods").join(id).join("mod.json"),
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"{name}","target":".","kind":"asi","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .fixture("write fixture");
        }
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\"),
                state.join("mods").join("b").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let plan = collect_run_plan(&root, "p").fixture("plan");
        assert_eq!(plan.files.total, SAMPLE_TWO);
        assert_eq!(plan.overwrites.len(), 1);
        assert!(
            plan.overwrites[0].ends_with("shared.asi"),
            "the overwritten destination is the file, not the game root: {:?}",
            plan.overwrites
        );
        assert_ne!(
            plan.overwrites[0],
            root.to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase()
        );

        fs::write(
            state.join("profiles").join("skip.json"),
            format!(
                r#"{{"version":1,"name":"skip","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}],"skip_files":["Shared.asi"]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\"),
                state.join("mods").join("b").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let skipped = collect_run_plan(&root, "skip").fixture("plan");
        assert_eq!(
            skipped.files.skipped, SAMPLE_TWO,
            "a single-file root is matched by its own file name"
        );
        assert!(skipped.overwrites.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `single_file_roots_preview_their_real_destination`, declared apart from the logic that reads them.
    fn single_file_roots_preview_their_real_destination_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("a", "Shared.asi"), ("b", "Shared.asi")];
    }
    #[test]
    fn run_plan_excludes_what_a_run_never_copies()
    {
        // Real shapes: FusionFix/ENB ship d3d9.dll as a bootstrap root, an
        // ordinary root can contain a loader DLL by accident, SA save files can
        // sit beside scripts, and a needs-review package is skipped entirely.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-run-plan-protected-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let state = state_directory(&root);
        let source = state.join("library").join("a").join("source");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("script.cs"), b"script").fixture("write fixture");
        fs::write(source.join("payload").join("d3d9.dll"), b"proxy").fixture("write fixture");
        fs::write(source.join("payload").join("GTASAsf1.b"), b"save").fixture("write fixture");
        fs::write(source.join("d3d9.dll"), b"proxy").fixture("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).fixture("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"CLEO","kind":"cleo","enabled":true,"optional":false}},{{"source":"d3d9.dll","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let blocked_source = state.join("library").join("blocked").join("source");
        fs::create_dir_all(&blocked_source).fixture("create fixture");
        fs::write(blocked_source.join("payload.asi"), b"pending").fixture("write fixture");
        fs::create_dir_all(state.join("mods").join("blocked")).fixture("create fixture");
        fs::write(
            state.join("mods").join("blocked").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"blocked","package":"x","source_root":"{}","enabled":true,"review":"needs-review","install_roots":[{{"source":".","target":".","kind":"asi","enabled":true,"optional":false}}]}}"#,
                blocked_source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"blocked","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\"),
                state.join("mods").join("blocked").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let plan = collect_run_plan(&root, "p").fixture("plan");
        assert_eq!(
            plan.files.total, 1,
            "only the ordinary script is a planned copy"
        );
        assert_eq!(plan.files.runtime, SAMPLE_TWO, "payload d3d9.dll and the bootstrap root");
        assert_eq!(plan.files.save, 1, "the SA save beside the script");
        assert_eq!(plan.files.review_blocked, 1, "the needs-review package");
        assert!(plan.overwrites.is_empty());

        let environment = collect_run_plan_including_runtime(&root, "p").fixture("environment plan");
        assert_eq!(
            environment.files.total, SAMPLE_THREE,
            "an environment materializes the runtime DLLs as well as the ordinary script"
        );
        assert_eq!(environment.files.runtime, 0, "nothing runtime is skipped in an environment");
        assert_eq!(environment.files.save, 1, "a save file is still never materialized");
        assert_eq!(environment.files.review_blocked, 1, "a needs-review package is still blocked");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn identity_check_reports_skipped_and_replaced_destinations()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-run-plan-identical-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("a").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join("same.txt"), b"same").fixture("write fixture");
        fs::write(source.join("changed.txt"), b"new").fixture("write fixture");
        fs::write(source.join("absent.txt"), b"absent").fixture("write fixture");
        fs::write(root.join("same.txt"), b"same").fixture("write fixture");
        fs::write(root.join("changed.txt"), b"old").fixture("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).fixture("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let plain = collect_run_plan(&root, "p").fixture("plain plan");
        assert_eq!(plain.files.total, SAMPLE_THREE);
        assert_eq!(plain.files.identical, 0, "content is not checked by default");
        assert_eq!(plain.files.existing, 0);

        let checked =
            collect_run_plan_with_identity(
                &root,
                "p",
                PlanDetail {
                    check_identical: true,
                    include_runtime: false,
                },
            ).fixture("identity plan");
        assert_eq!(checked.files.identical, 1, "same.txt is skipped by a run");
        assert_eq!(checked.files.existing, 1, "changed.txt replaces existing bytes");
        assert_eq!(checked.files.total, SAMPLE_TWO, "the identical file is not a copy");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
