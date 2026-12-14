
/// A built environment whose profile no longer exists is a full copy of the
/// game that nothing reaches again: no launch, rebuild or gc names it, and
/// the environment views list only profiles that exist. A backup restore
/// drops profiles created after the backup and leaves their environments; so
/// did deleting or renaming a profile before its environment was retired with
/// it, and so does removing a profile file by hand. Each is named with its
/// size and the command that moves it to the trash.
fn collect_orphaned_environment_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let state = state_directory(game_root);
    let Ok(entries) = fs::read_dir(state.join("deployments")) else {
        return;
    };
    let profiles = state.join("profiles");
    let mut orphaned: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|entry| (entry.file_name().to_string_lossy().to_string(), entry.path()))
        // A name starting with a dot is a build still staging.
        .filter(|(name, path)| !name.starts_with('.') && path.join("root").is_dir())
        .filter(|(name, _)| !profiles.join(format!("{name}.json")).is_file())
        .collect();
    orphaned.sort();
    for (name, path) in orphaned
    {
        let bytes = super::snapshot_age::tree_bytes(&path);
        FindingDraft::new(
            "environment",
            &format!("environment.{name}.orphaned"),
            Severity::Warning,
            &format!("environment `{name}` has no profile"),
        )
        .detail(format!(
            "deployments/{name} holds a built environment ({}) whose profile no longer exists; nothing launches, rebuilds or cleans it up.",
            human_bytes(bytes)
        ))
        .evidence(vec![path.display().to_string()])
        .fix(format!(
            "Run `environment delete {name} --yes` to move it to the trash, or restore its profile (`backup list`, `trash list`)."
        ))
        .push(findings);
    }
}
