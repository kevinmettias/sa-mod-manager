#[cfg(test)]
mod non_ascii_case_tests
{
    use super::*;

    /// Fixture load orders: the earlier and the later of the two mods.
    const EARLIER: i32 = 100;
    const LATER: i32 = 200;


    #[test]
    fn a_preview_reports_an_overwrite_between_names_differing_in_non_ascii_case()
    {
        // NTFS folds case beyond ASCII: `Äpfel.cs` and `äpfel.cs` are one file,
        // which a run writes twice and the later mod wins. The preview keyed
        // destinations by ASCII lowercase, saw two files and reported no
        // overwrite.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-run-plan-unicode-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let mut members = Vec::new();
        for (id, name, load_order) in a_preview_reports_an_overwrite_between_names_differing_in_non_ascii_case_cases()
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(source.join("files")).fixture("create source");
            fs::write(source.join("files").join(name), id).fixture("write file");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("mod folder")).fixture("create mod folder");
            let mod_json = serde_json::json!({
                "version": 1,
                "id": id,
                "package": "x",
                "source_root": source.display().to_string(),
                "enabled": true,
                "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
            });
            fs::write(&config, mod_json.to_string()).fixture("write mod.json");
            members.push(serde_json::json!({
                "id": id, "enabled": true, "load_order": load_order, "config": config.display().to_string()
            }));
        }
        fs::create_dir_all(state.join("profiles")).fixture("create profiles");
        let profile = serde_json::json!({"version": 1, "name": "p", "mods": members});
        fs::write(state.join("profiles").join("p.json"), profile.to_string()).fixture("write profile");

        let plan = collect_run_plan(&root, "p").fixture("plan");

        assert_eq!(plan.overwrites.len(), 1, "{:?}", plan.overwrites);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `a_preview_reports_an_overwrite_between_names_differing_in_non_ascii_case`, declared apart from the logic that reads them.
    fn a_preview_reports_an_overwrite_between_names_differing_in_non_ascii_case_cases() -> Vec<(&'static str, &'static str, i32)>
    {
        return vec![("a", "\u{c4}pfel.cs", EARLIER), ("b", "\u{e4}pfel.cs", LATER)];
    }
}
