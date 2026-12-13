#[cfg(test)]
mod priority_fix_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    /// The bundled rule that orders Proper Fixes above RoSA Evolved.
    const PROPER_FIXES_RULE: &str = "priority-proper-fixes-above-rosa";
    /// Priorities the user pinned the other way round.
    const PINNED_LOW: i32 = 10;
    const PINNED_HIGH: i32 = 90;


    #[test]
    fn a_priority_fix_moves_the_folders_the_rule_found()
    {
        // A `priority_above` rule finds its folders by a fragment of their
        // name (`proper fixes`). Its fix pinned priorities under the fragment
        // itself, which names no folder, so a run never applied them:
        // `doctor --fix` reported the order fixed and nothing changed.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-priority-fix-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&root).fixture("create state");
        for (id, folder) in a_priority_fix_moves_the_folders_the_rule_found_cases()
        {
            let source = root.join("sources").join(id);
            fs::create_dir_all(&source).fixture("create source");
            fs::write(source.join("fix.dff"), b"dff").fixture("write payload");
            let config = state_directory(&root).join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
            let mod_json = serde_json::json!({
                "version": 1,
                "id": id,
                "package": "x",
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [{"source": ".", "target": format!("modloader/{folder}"), "kind": "modloader", "enabled": true, "optional": false}]
            });
            fs::write(&config, mod_json.to_string()).fixture("write mod.json");
            add_mod_to_profile_json(&root, "default", &config).fixture("add the mod");
        }
        // The run orders the pair by the rule; priorities pinned by hand win.
        let state = state_directory(&root);
        let mut overrides = super::super::modloader_priority::read_modloader_overrides(&state, "default");
        super::super::modloader_priority::set_folder_priority(&mut overrides, "1 Proper Fixes", Some(PINNED_LOW));
        super::super::modloader_priority::set_folder_priority(&mut overrides, "RoSA Project Evolved v2", Some(PINNED_HIGH));
        super::super::modloader_priority::write_modloader_overrides(&state, "default", &overrides)
            .fixture("pin the priorities");
        let is_violated = || {
            return check_profile_compat(&root, "default")
                .fixture("check the profile")
                .iter()
                .any(|finding| finding.rule == PROPER_FIXES_RULE);
        };
        assert!(is_violated(), "RoSA starts above Proper Fixes");

        apply_compat_fixes(&root, "default").fixture("apply the fixes");

        assert!(!is_violated(), "the fix puts Proper Fixes above RoSA");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `a_priority_fix_moves_the_folders_the_rule_found`, declared apart from the logic that reads them.
    fn a_priority_fix_moves_the_folders_the_rule_found_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("proper_fixes_for_rosa_evolved", "1 Proper Fixes"), ("rosa_evolved", "RoSA Project Evolved v2")];
    }
}
