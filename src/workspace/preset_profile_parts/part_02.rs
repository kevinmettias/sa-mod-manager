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
