// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;


/// Export an imported mod as a `.wrap` package: the library source plus a
/// manifest describing the same install roots, so the manager (or another
/// machine) can reproduce the install without readme heuristics.
pub(crate) fn export_wrap(
    game_root: &Path,
    mod_id: &str,
    output: Option<&Path>,
) -> Result<PathBuf, AppError>
{
    let id = safe_name(mod_id);
    let config_path = state_directory(game_root)
        .join("mods")
        .join(&id)
        .join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let Some(source_root) = &config.source_root else {
        return Err(AppError::Usage(format!(
            "mod `{id}` has no source_root; import it first"
        )));
    };
    if !source_root.exists()
    {
        return Err(AppError::Usage(format!(
            "mod `{id}` source does not exist: {}",
            source_root.display()
        )));
    }
    let output = output
        .map(Path::to_path_buf)
        .unwrap_or_else(|| state_directory(game_root).join("exports").join(format!("{id}.wrap")));
    if let Some(parent) = output.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let temp = output.with_extension("wrap.tmp");
    if temp.exists()
    {
        fs::remove_file(&temp)?;
    }
    // The game the install roots were made for: an import into another
    // game is refused.
    let made_for = crate::game::GameContext::resolve(game_root).game_identity();
    let made_for = made_for.as_deref();
    let result = write_wrap(source_root, &config, &temp, made_for);
    if let Err(err) = result
    {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    if output.exists()
    {
        fs::remove_file(&output)?;
    }
    fs::rename(&temp, &output)
        .with_context(|| format!("finalize wrap {}", output.display()))?;
    return Ok(output);
}

fn write_wrap(
    source_root: &Path,
    config: &ModConfigJson,
    temp: &Path,
    made_for: Option<&str>,
) -> Result<(), AppError>
{
    use zip::write::SimpleFileOptions;
    let file = fs::File::create(temp)?;
    let mut zip = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    let roots: Vec<serde_json::Value> = config
        .install_roots
        .iter()
        .map(|root| {
            serde_json::json!({
                "source": root.source,
                "target": root.target,
                "kind": root.kind,
                "enabled": root.enabled,
                "optional": root.optional,
            })
        })
        .collect();
    let manifest = serde_json::json!({
        "version": 1,
        "name": config.id,
        "game": made_for,
        "install_roots": roots,
    });
    let manifest_text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize wrap manifest: {err}")))?;

    let files = if source_root.is_file()
    {
        vec![source_root.to_path_buf()]
    }
    else
    {
        collect_files_recursive(source_root)?
    };
    for path in files
    {
        let relative = path.strip_prefix(source_root).unwrap_or(&path);
        let name = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("/");
        if name.is_empty()
        {
            continue;
        }
        if name.eq_ignore_ascii_case("wrap.json")
        {
            // A source imported before the importer stripped its own manifest
            // still holds it; the export writes the authoritative manifest, so
            // the stale copy is skipped rather than failing the export.
            continue;
        }
        zip.start_file(&name, options)
            .map_err(|err| AppError::Tool(format!("write wrap entry {name}: {err}")))?;
        let bytes = fs::read(&path)?;
        zip.write_all(&bytes)?;
    }
    zip.start_file("wrap.json", options)
        .map_err(|err| AppError::Tool(format!("write wrap manifest: {err}")))?;
    zip.write_all(manifest_text.as_bytes())?;
    zip.finish()
        .map_err(|err| AppError::Tool(format!("finish wrap: {err}")))?;
    return Ok(());
}

/// Remove the wrapper manifest from an extracted staging tree. It is package
/// metadata, not mod content: a library source that contains it shows up as a
/// manual step and makes a later `wrap export` refuse.
pub(crate) fn strip_wrap_manifest(source: &Path) -> Result<(), AppError>
{
    for name in ["wrap.json", "manifest.json", "package.wrap.json"]
    {
        let path = source.join(name);
        if path.is_file()
        {
            fs::remove_file(&path)?;
        }
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn exported_wrap_round_trips_through_analysis()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-wrap-export-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("probe").join("source");
        fs::create_dir_all(source.join("files")).fixture("create fixture");
        fs::write(source.join("files").join("script.cs"), b"script").fixture("write fixture");
        let config_dir = state.join("mods").join("probe");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        fs::write(
            config_dir.join("mod.json"),
            format!(
                r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let output = export_wrap(&root, "probe", None).fixture("export");
        assert!(output.extension().and_then(OsStr::to_str) == Some("wrap"));
        let report = analyze_package(&output, &root).fixture("analyze exported wrap");
        assert_eq!(report.manifest_roots.len(), 1);
        let manifest_root = report.manifest_roots.first().fixture("one manifest root");
        assert_eq!(manifest_root.source, "files");
        assert_eq!(manifest_root.target, "CLEO");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_wrap_made_for_another_game_is_refused()
    {
        // A .wrap did not say which game its install roots were made for. A
        // San Andreas mod's `modloader/<mod>` root imported into GTA V as it
        // was, bound for a folder that game never reads.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-wrap-other-game-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let san_andreas = root.join("sa");
        let gta_v = root.join("gtav");
        let source = state_directory(&san_andreas).join("library").join("car").join("source");
        fs::create_dir_all(source.join("Car")).fixture("create source");
        fs::create_dir_all(&gta_v).fixture("create gta v");
        fs::write(san_andreas.join("gta_sa.exe"), b"exe").fixture("write sa exe");
        fs::write(gta_v.join("GTA5.exe"), b"exe").fixture("write gta v exe");
        fs::write(source.join("Car").join("car.dff"), b"model").fixture("write model");
        let config_dir = state_directory(&san_andreas).join("mods").join("car");
        fs::create_dir_all(&config_dir).fixture("create config");
        let config = serde_json::json!({
            "version": 1, "id": "car", "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [{"source": "Car", "target": "modloader/100_car", "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(config_dir.join("mod.json"), config.to_string()).fixture("write config");
        let output = export_wrap(&san_andreas, "car", None).fixture("export");

        let refused = analyze_package(&output, &gta_v);

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("GTA San Andreas"), "the refusal names the wrap's game: {message}");
        analyze_package(&output, &san_andreas).fixture("the same game reads it");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_imported_wrap_installs_into_its_own_modloader_folder()
    {
        // A wrap records its roots as the exporting game resolved them, the
        // mod's ModLoader folder by that game's id (`modloader/100_car`).
        // Imported under another id, the mod still deployed into 100_car: a
        // different mod of that id shared the folder, its priority and its
        // ignore rule. A deeper part of the folder keeps its place.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-wrap-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = state_directory(&root).join("library").join("car").join("source");
        fs::create_dir_all(source.join("Car")).fixture("create source");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(source.join("Car").join("car.dff"), b"model").fixture("write model");
        fs::write(source.join("Car").join("car.txd"), b"texture").fixture("write texture");
        let config_dir = state_directory(&root).join("mods").join("car");
        fs::create_dir_all(&config_dir).fixture("create config");
        let config = serde_json::json!({
            "version": 1, "id": "car", "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "install_roots": [
                {"source": "Car/car.dff", "target": "modloader/100_car", "kind": "modloader", "enabled": true, "optional": false},
                {"source": "Car/car.txd", "target": "modloader/100_car/gta3.img", "kind": "modloader", "enabled": true, "optional": false}
            ]
        });
        fs::write(config_dir.join("mod.json"), config.to_string()).fixture("write config");
        let exported = export_wrap(&root, "car", None).fixture("export");
        let renamed = root.join("other.wrap");
        fs::copy(&exported, &renamed).fixture("save the wrap under another name");
        let report = analyze_package(&renamed, &root).fixture("analyze the wrap");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let plan = build_install_plan(&report, &options);

        let own = root.join("modloader").join(crate::settings::modloader_folder_name("other"));
        let mut targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();
        targets.sort();
        assert_eq!(targets, vec![own.clone(), own.join("gta3.img")]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_imported_wrap_keeps_the_option_its_roots_install()
    {
        // A wrap carries the mod's roots, so the option chosen before export
        // installs, but the choice itself was not recorded: the imported mod
        // listed no option chosen and the installed one as skipped, and
        // `option <mod> <installed option> off` refused it as not selected.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-wrap-option-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let chrome = "Rims/Option A - Chrome";
        let black = "Rims/Option B - Black";
        let source = state_directory(&root).join("library").join("rims").join("source");
        for option in [chrome, black]
        {
            fs::create_dir_all(source.join(option)).fixture("create option");
            fs::write(source.join(option).join("wheels.dff"), option).fixture("write model");
        }
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let config_dir = state_directory(&root).join("mods").join("rims");
        fs::create_dir_all(&config_dir).fixture("create config");
        let config = serde_json::json!({
            "version": 1, "id": "rims", "package": "x", "source_root": source.display().to_string(), "enabled": true,
            "available_options": [chrome, black], "included_options": [chrome],
            "install_roots": [{"source": chrome, "target": "modloader/100_rims", "kind": "modloader", "enabled": true, "optional": false}]
        });
        fs::write(config_dir.join("mod.json"), config.to_string()).fixture("write config");
        let exported = export_wrap(&root, "rims", None).fixture("export");
        let report = analyze_package(&exported, &root).fixture("analyze the wrap");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let plan = build_install_plan(&report, &options);

        assert_eq!(plan.included_options, vec![chrome.to_string()]);
        assert_eq!(plan.skipped_options, vec![black.to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
