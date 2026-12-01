use crate::prelude::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RunPlanRoot
{
    pub(crate) mod_id: String,
    pub(crate) load_order: i32,
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) kind: String,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) source_exists: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RunPlan
{
    pub(crate) profile: String,
    pub(crate) roots: Vec<RunPlanRoot>,
    pub(crate) total_files: usize,
    pub(crate) total_bytes: u64,
    pub(crate) overwrites: Vec<String>,
    pub(crate) missing_sources: Vec<String>,
}

/// A read-only preview of what a profile run would copy: roots, sizes, and
/// files claimed by more than one root (later load order wins).
pub(crate) fn collect_run_plan(game_root: &Path, profile_name: &str) -> Result<RunPlan, AppError>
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
    let skip_files: Vec<String> = profile
        .extra
        .get("skip_files")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let winners: BTreeMap<String, String> = profile
        .extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter_map(|(pattern, winner)| {
                    winner
                        .as_str()
                        .map(|winner| (pattern.clone(), winner.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut plan = RunPlan {
        profile: profile_name.to_string(),
        roots: Vec::new(),
        total_files: 0,
        total_bytes: 0,
        overwrites: Vec::new(),
        missing_sources: Vec::new(),
    };
    let mut destinations: BTreeMap<String, String> = BTreeMap::new();
    for entry in profile.mods
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            plan.missing_sources.push(format!("{} (config)", entry.id));
            continue;
        };
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            if !root.enabled
            {
                continue;
            }
            let source = if root.source == "."
            {
                source_root.clone()
            }
            else
            {
                source_root.join(path_from_package_root(&root.source)?)
            };
            let source_exists = source.exists();
            let target_root = game_root.join(path_from_package_root(&root.target)?);
            let policy = CopyPolicy {
                skip: &skip_files,
                winners: if winners.is_empty() {
                    None
                } else {
                    Some(&winners)
                },
                mod_id: &entry.id,
            };
            let mut files: Vec<PathBuf> = if source_exists
            {
                if source.is_file()
                {
                    vec![source.clone()]
                }
                else
                {
                    collect_files_recursive(&source).unwrap_or_default()
                }
            }
            else
            {
                plan.missing_sources.push(format!("{}: {}", entry.id, source.display()));
                Vec::new()
            };
            files.retain(|file| {
                let relative = file.strip_prefix(&source).unwrap_or(file);
                !should_skip_file(&skip_files, relative)
                    && destination_winner_allows(&policy, &target_root.join(relative), game_root)
            });
            let bytes: u64 = files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum();
            let file_count = files.len();
            plan.total_files += file_count;
            plan.total_bytes += bytes;
            // Track which root claims each destination for overwrite detection.
            if source_exists
            {
                for file in &files
                {
                    let relative = file.strip_prefix(&source).unwrap_or(file);
                    let destination = target_root.join(relative);
                    let key = destination
                        .to_string_lossy()
                        .replace('\\', "/")
                        .to_ascii_lowercase();
                    if let Some(previous) = destinations.insert(key.clone(), entry.id.clone())
                        && previous != entry.id
                        && !plan.overwrites.contains(&key)
                    {
                        plan.overwrites.push(key);
                    }
                }
            }
            plan.roots.push(RunPlanRoot {
                mod_id: entry.id.clone(),
                load_order: entry.load_order,
                source: root.source.clone(),
                target: root.target.clone(),
                kind: root.kind.clone(),
                files: file_count,
                bytes,
                source_exists,
            });
        }
    }
    plan.overwrites.sort();
    return Ok(plan);
}

#[cfg(test)]
mod tests
{
    use super::*;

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
        fs::create_dir_all(source_a.join("files")).expect("create fixture");
        fs::create_dir_all(source_b.join("files")).expect("create fixture");
        fs::write(source_a.join("files").join("same.cs"), b"a").expect("write fixture");
        fs::write(source_b.join("files").join("same.cs"), b"b").expect("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).expect("create fixture");
        fs::create_dir_all(state.join("mods").join("b")).expect("create fixture");
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source_a.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            state.join("mods").join("b").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"b","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source_b.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\"),
                state.join("mods").join("b").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let plan = collect_run_plan(&root, "p").expect("plan");
        assert_eq!(plan.total_files, 2);
        assert_eq!(plan.roots.len(), 2);
        assert_eq!(plan.overwrites.len(), 1);
        assert!(plan.overwrites[0].ends_with("cleo/same.cs"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
