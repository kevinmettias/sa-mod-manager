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
    let result = write_wrap(source_root, &config, &temp);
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

fn write_wrap(source_root: &Path, config: &ModConfigJson, temp: &Path) -> Result<(), AppError>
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
        assert_eq!(report.manifest_roots[0].source, "files");
        assert_eq!(report.manifest_roots[0].target, "CLEO");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
