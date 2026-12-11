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

/// One file a run would place, for deployment engines that build their own
/// root (copy-on-write) or link files instead of copying them.
#[derive(Clone, Debug)]
pub(crate) struct RunPlanPlacement
{
    pub(crate) mod_id: String,
    pub(crate) source: PathBuf,
    pub(crate) destination: PathBuf,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct RunPlan
{
    pub(crate) profile: String,
    pub(crate) roots: Vec<RunPlanRoot>,
    /// How many files the run plans, and why the rest are not copied.
    #[serde(flatten)]
    pub(crate) files: RunPlanFileCounts,
    pub(crate) total_bytes: u64,
    pub(crate) overwrites: Vec<String>,
    pub(crate) missing_sources: Vec<String>,
    /// Detected option groups per enabled mod (quality tiers, variants,
    /// distributions). Their content is included only when chosen at import;
    /// the preview names them so excluded payloads are not a mystery.
    pub(crate) option_choices: BTreeMap<String, Vec<String>>,
    /// Per-file placements used by the deployment engines; skipped from the
    /// preview JSON so the summary stays small.
    #[serde(skip)]
    pub(crate) placements: Vec<RunPlanPlacement>,
    /// Destinations of the already-present files above: an adopted mod is
    /// deployed where it lies, so an engine that builds its own root must
    /// carry these files over from the game instead of leaving them out.
    #[serde(skip)]
    pub(crate) in_place: Vec<PathBuf>,
}

/// The root and mod one placement batch belongs to.
struct PlacementScope<'a>
{
    source: &'a Path,
    target_root: &'a Path,
    single_file: bool,
    mod_id: &'a str,
}

/// Record each planned file's placement and detect overwritten destinations.
fn record_plan_placements(
    plan: &mut RunPlan,
    files: &[PathBuf],
    scope: PlacementScope<'_>,
    destinations: &mut BTreeMap<String, String>,
)
{
    let PlacementScope {
        source,
        target_root,
        single_file,
        mod_id,
    } = scope;
    for file in files
    {
        let destination = install_root_destination(file, source, target_root, if single_file { RootShape::SingleFile } else { RootShape::Tree });
        plan.placements.push(RunPlanPlacement {
            mod_id: mod_id.to_string(),
            source: file.clone(),
            destination: destination.clone(),
        });
        let key = destination
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        let Some(previous) = destinations.insert(key.clone(), mod_id.to_string())
        else
        {
            continue;
        };
        if previous != mod_id && !plan.overwrites.contains(&key)
        {
            plan.overwrites.push(key);
        }
    }
}

/// Per-file tallies for a preview: the total, and each reason a planned file is
/// not copied (skipped, suppressed, already present, identical, replaced,
/// runtime, save data, or held back for review).
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(crate) struct RunPlanFileCounts
{
    #[serde(rename = "total_files")]
    pub(crate) total: usize,
    /// Files a `skip_files` pattern keeps out of the run.
    #[serde(rename = "skipped_files")]
    pub(crate) skipped: usize,
    /// Files a per-destination `winners` override suppresses.
    #[serde(rename = "suppressed_files")]
    pub(crate) suppressed: usize,
    /// Files whose source already is the destination (adopted identity roots);
    /// the copy engine skips identical files, so these are not copies.
    #[serde(rename = "already_present_files")]
    pub(crate) already_present: usize,
    /// Destinations already holding identical bytes, counted only when the
    /// preview asked for content checks; a run skips them.
    #[serde(rename = "identical_files")]
    pub(crate) identical: usize,
    /// Planned files that would replace an existing destination file (the run
    /// backs it up first). Counted only when the preview asked for content
    /// checks, so an unverified destination is never claimed as identical.
    #[serde(rename = "existing_files")]
    pub(crate) existing: usize,
    /// Runtime-layer files (bootstrap roots, loader DLLs, the game executable)
    /// a run never copies; they are installed explicitly outside the run.
    #[serde(rename = "runtime_files")]
    pub(crate) runtime: usize,
    /// Save-data files a run never copies; they belong in the user's save folder.
    #[serde(rename = "save_files")]
    pub(crate) save: usize,
    /// Files held back because their package still needs review.
    #[serde(rename = "review_blocked_files")]
    pub(crate) review_blocked: usize,
}

/// The files one install root contributes to a preview.
fn source_files_for_preview(
    source: &Path,
    entry_id: &str,
    plan: &mut RunPlan,
) -> Vec<PathBuf>
{
    if !source.exists()
    {
        plan.missing_sources
            .push(format!("{entry_id}: {}", source.display()));
        return Vec::new();
    }
    if source.is_file()
    {
        return vec![source.to_path_buf()];
    }
    return collect_files_recursive(source).unwrap_or_default();
}

/// A read-only preview of what a profile run would copy: roots, sizes, and
/// files claimed by more than one root (later load order wins).
/// What detail a run preview computes beyond the planned operations.
#[derive(Clone, Copy)]
pub(crate) struct PlanDetail
{
    pub(crate) check_identical: bool,
    pub(crate) include_runtime: bool,
}

pub(crate) fn collect_run_plan(game_root: &Path, profile_name: &str) -> Result<RunPlan, AppError>
{
    return collect_run_plan_with_identity(
        game_root,
        profile_name,
        PlanDetail {
            check_identical: false,
            include_runtime: false,
        },
    );
}

/// The same preview, optionally hashing each destination to report what the
/// run would skip as already identical and what it would replace.
pub(crate) fn collect_run_plan_with_identity(
    game_root: &Path,
    profile_name: &str,
    detail: PlanDetail,
) -> Result<RunPlan, AppError>
{
    return collect_run_plan_with_options(game_root, profile_name, detail);
}

/// The same preview with runtime-layer files included: a loader proxy DLL or
/// the game executable is a planned copy. Only an environment build calls
/// this; an ordinary run must never write one into the live base.
pub(crate) fn collect_run_plan_including_runtime(
    game_root: &Path,
    profile_name: &str,
) -> Result<RunPlan, AppError>
{
    return collect_run_plan_with_options(
        game_root,
        profile_name,
        PlanDetail {
            check_identical: false,
            include_runtime: true,
        },
    );
}

fn collect_run_plan_with_options(
    game_root: &Path,
    profile_name: &str,
    detail: PlanDetail,
) -> Result<RunPlan, AppError>
{
    let check_identical = detail.check_identical;
    let include_runtime = detail.include_runtime;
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
    // The preview decides winners exactly as the run does.
    let winner_provides = crate::planning::winner_provided_destinations(
        &profile.mods,
        game_root,
        &winners,
        &skip_files,
    );
    let mut plan = RunPlan {
        profile: profile_name.to_string(),
        roots: Vec::new(),
        files: RunPlanFileCounts::default(),
        total_bytes: 0,
        overwrites: Vec::new(),
        missing_sources: Vec::new(),
        option_choices: BTreeMap::new(),
        placements: Vec::new(),
        in_place: Vec::new(),
    };
    let mut destinations: BTreeMap<String, String> = BTreeMap::new();
    for entry in profile.mods
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            plan.missing_sources.push(format!("{} (config)", entry.id));
            continue;
        };
        // A mod disabled in its own mod.json deploys nothing on a run (see
        // mod_config_deploys); one awaiting review is counted below.
        if !config.enabled
        {
            continue;
        }
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        if !config.available_options.is_empty()
        {
            plan.option_choices
                .insert(entry.id.clone(), config.available_options.clone());
        }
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
            let single_file = source.is_file();
            let target_root = game_root.join(path_from_package_root(&root.target)?);
            let policy = CopyPolicy {
                skip: &skip_files,
                winners: if winners.is_empty() {
                    None
                } else {
                    Some(&winners)
                },
                winner_provides: Some(&winner_provides),
                mod_id: &entry.id,
            };
            let mut planned_files =
                source_files_for_preview(&source, &entry.id, &mut plan);
            // Mirror what a run actually does with this root: a needs-review
            // package and a bootstrap root are never materialized, so their
            // files are previewed separately, not as planned copies.
            if config.review.as_deref() == Some("needs-review")
            {
                plan.files.review_blocked += planned_files.len();
                planned_files.clear();
            }
            else if root.kind.eq_ignore_ascii_case("bootstrap") && !include_runtime
            {
                plan.files.runtime += planned_files.len();
                planned_files.clear();
            }
            else
            {
                planned_files.retain(|file| {
                    let relative = install_root_relative(file, &source, if single_file { RootShape::SingleFile } else { RootShape::Tree });
                    let destination =
                        install_root_destination(file, &source, &target_root, if single_file { RootShape::SingleFile } else { RootShape::Tree });
                    if is_runtime_layer_file(file) && !include_runtime
                    {
                        plan.files.runtime += 1;
                        return false;
                    }
                    if is_save_file(file, game_root)
                    {
                        plan.files.save += 1;
                        return false;
                    }
                    if paths_equal_ignore_case(file, &destination)
                    {
                        // Adopted identity root: the source already is the
                        // destination, so materialization skips it as identical.
                        plan.files.already_present += 1;
                        plan.in_place.push(destination);
                        return false;
                    }
                    if should_skip_file(&skip_files, &relative)
                    {
                        plan.files.skipped += 1;
                        return false;
                    }
                    if !destination_winner_allows(&policy, &destination, game_root)
                    {
                        plan.files.suppressed += 1;
                        return false;
                    }
                    true
                });
            }
            planned_files = classify_plan_destinations(
                &mut plan,
                planned_files,
                PlanDestinationCheck {
                    source: &source,
                    target_root: &target_root,
                    game_root,
                    single_file,
                    check_identical,
                },
            );
            let bytes: u64 = planned_files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum();
            let file_count = planned_files.len();
            plan.files.total += file_count;
            plan.total_bytes += bytes;
            // Track which root claims each destination for overwrite detection.
            if source_exists
            {
                record_plan_placements(
                    &mut plan,
                    &planned_files,
                    PlacementScope {
                        source: &source,
                        target_root: &target_root,
                        single_file,
                        mod_id: &entry.id,
                    },
                    &mut destinations,
                );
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

/// Where one root's files land, plus whether the preview should hash them.
#[derive(Clone, Copy)]
struct PlanDestinationCheck<'a>
{
    source: &'a Path,
    target_root: &'a Path,
    game_root: &'a Path,
    single_file: bool,
    check_identical: bool,
}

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

fn paths_equal_ignore_case(left: &Path, right: &Path) -> bool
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
    fn identity_roots_are_reported_as_already_present()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-run-plan-identity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(root.join("Mods").join("MyMod")).expect("create fixture");
        fs::write(root.join("Mods").join("MyMod").join("a.xtbl"), b"x")
            .expect("write fixture");
        fs::create_dir_all(state.join("mods").join("live")).expect("create fixture");
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(
            state.join("mods").join("live").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"live","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"Mods/MyMod","target":"Mods/MyMod","kind":"direct_managed","enabled":true,"optional":false}}]}}"#,
                root.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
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
        .expect("write fixture");

        let plan = collect_run_plan(&root, "p").expect("plan");
        assert_eq!(plan.files.total, 0);
        assert_eq!(plan.files.already_present, 1);
        assert_eq!(plan.roots[0].files, 0);
        fs::remove_dir_all(&root).expect("remove fixture");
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
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"available_options":["1 - High","2 - Low"],"install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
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
        fs::write(source_a.join("files").join("skip.me"), b"skip").expect("write fixture");
        fs::write(
            state.join("profiles").join("p2.json"),
            format!(
                r#"{{"version":1,"name":"p2","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"b","enabled":true,"load_order":200,"config":"{}"}}],"skip_files":["skip.me"],"winners":{{"CLEO/same.cs":"a"}}}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\"),
                state.join("mods").join("b").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        let plan = collect_run_plan(&root, "p2").expect("plan");
        assert_eq!(plan.files.total, 1);
        assert_eq!(plan.files.skipped, 1);
        assert_eq!(plan.files.suppressed, 1);
        assert!(plan.overwrites.is_empty());
        fs::remove_dir_all(&root).expect("remove fixture");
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
        for (id, name) in [("a", "Shared.asi"), ("b", "Shared.asi")]
        {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(&source).expect("create fixture");
            fs::write(source.join(name), b"plugin").expect("write fixture");
            fs::create_dir_all(state.join("mods").join(id)).expect("create fixture");
            fs::write(
                state.join("mods").join(id).join("mod.json"),
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"{name}","target":".","kind":"asi","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .expect("write fixture");
        }
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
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
        .expect("write fixture");
        let skipped = collect_run_plan(&root, "skip").expect("plan");
        assert_eq!(
            skipped.files.skipped, SAMPLE_TWO,
            "a single-file root is matched by its own file name"
        );
        assert!(skipped.overwrites.is_empty());
        fs::remove_dir_all(&root).expect("remove fixture");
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
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let state = state_directory(&root);
        let source = state.join("library").join("a").join("source");
        fs::create_dir_all(source.join("payload")).expect("create fixture");
        fs::write(source.join("payload").join("script.cs"), b"script").expect("write fixture");
        fs::write(source.join("payload").join("d3d9.dll"), b"proxy").expect("write fixture");
        fs::write(source.join("payload").join("GTASAsf1.b"), b"save").expect("write fixture");
        fs::write(source.join("d3d9.dll"), b"proxy").expect("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).expect("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"CLEO","kind":"cleo","enabled":true,"optional":false}},{{"source":"d3d9.dll","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        let blocked_source = state.join("library").join("blocked").join("source");
        fs::create_dir_all(&blocked_source).expect("create fixture");
        fs::write(blocked_source.join("payload.asi"), b"pending").expect("write fixture");
        fs::create_dir_all(state.join("mods").join("blocked")).expect("create fixture");
        fs::write(
            state.join("mods").join("blocked").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"blocked","package":"x","source_root":"{}","enabled":true,"review":"needs-review","install_roots":[{{"source":".","target":".","kind":"asi","enabled":true,"optional":false}}]}}"#,
                blocked_source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}},{{"id":"blocked","enabled":true,"load_order":200,"config":"{}"}}]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\"),
                state.join("mods").join("blocked").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let plan = collect_run_plan(&root, "p").expect("plan");
        assert_eq!(
            plan.files.total, 1,
            "only the ordinary script is a planned copy"
        );
        assert_eq!(plan.files.runtime, SAMPLE_TWO, "payload d3d9.dll and the bootstrap root");
        assert_eq!(plan.files.save, 1, "the SA save beside the script");
        assert_eq!(plan.files.review_blocked, 1, "the needs-review package");
        assert!(plan.overwrites.is_empty());

        let environment = collect_run_plan_including_runtime(&root, "p").expect("environment plan");
        assert_eq!(
            environment.files.total, SAMPLE_THREE,
            "an environment materializes the runtime DLLs as well as the ordinary script"
        );
        assert_eq!(environment.files.runtime, 0, "nothing runtime is skipped in an environment");
        assert_eq!(environment.files.save, 1, "a save file is still never materialized");
        assert_eq!(environment.files.review_blocked, 1, "a needs-review package is still blocked");
        fs::remove_dir_all(&root).expect("remove fixture");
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
        fs::create_dir_all(&source).expect("create fixture");
        fs::write(source.join("same.txt"), b"same").expect("write fixture");
        fs::write(source.join("changed.txt"), b"new").expect("write fixture");
        fs::write(source.join("absent.txt"), b"absent").expect("write fixture");
        fs::write(root.join("same.txt"), b"same").expect("write fixture");
        fs::write(root.join("changed.txt"), b"old").expect("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).expect("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                state.join("mods").join("a").join("mod.json").display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let plain = collect_run_plan(&root, "p").expect("plain plan");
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
            ).expect("identity plan");
        assert_eq!(checked.files.identical, 1, "same.txt is skipped by a run");
        assert_eq!(checked.files.existing, 1, "changed.txt replaces existing bytes");
        assert_eq!(checked.files.total, SAMPLE_TWO, "the identical file is not a copy");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
