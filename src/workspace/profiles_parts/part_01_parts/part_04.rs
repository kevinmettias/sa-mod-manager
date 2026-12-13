#[cfg(test)]
mod load_order_limit_tests
{
    use super::*;
    use crate::prelude::FixtureValue;


    #[test]
    fn a_mod_added_after_the_highest_load_order_still_loads_last()
    {
        // A new member goes one step after the highest load order. One set
        // near the integer limit (`profile-order p m 2147483647`) overflowed:
        // a debug build panicked, and a release build wrapped the new mod to a
        // negative order, so it loaded first and lost every conflict.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-load-order-limit-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        ensure_state(&root).fixture("create state");
        let mut configs = Vec::new();
        for id in a_mod_added_after_the_highest_load_order_still_loads_last_cases()
        {
            let config = state_directory(&root).join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
            let mod_json = serde_json::json!({
                "version": 1, "id": id, "package": "x", "enabled": true, "install_roots": []
            });
            fs::write(&config, mod_json.to_string()).fixture("write mod.json");
            configs.push(config);
        }
        add_mod_to_profile_json(&root, "default", &configs[0]).fixture("add the first mod");
        let selection = super::super::membership::ProfileModSelection {
            profile_name: "default",
            mod_id: "early",
        };
        super::super::membership::set_profile_mod_order(&root, selection, i32::MAX).fixture("order it last");

        add_mod_to_profile_json(&root, "default", &configs[1]).fixture("add a mod after it");

        let profile = load_profile_for_edit(&root, "default").fixture("read profile");
        let order = |id: &str| {
            return profile.mods.iter().find(|entry| entry.id == id).fixture("member").load_order;
        };
        assert!(order("added") >= order("early"), "{:?}", profile.mods);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `a_mod_added_after_the_highest_load_order_still_loads_last`, declared apart from the logic that reads them.
    fn a_mod_added_after_the_highest_load_order_still_loads_last_cases() -> Vec<&'static str>
    {
        return vec!["early", "added"];
    }
}
