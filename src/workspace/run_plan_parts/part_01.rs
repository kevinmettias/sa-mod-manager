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
    /// Files that would land in the manager's own state folder; a run never
    /// writes them.
    #[serde(rename = "manager_state_files")]
    pub(crate) manager_state: usize,
    /// Files held back because their package still needs review.
    #[serde(rename = "review_blocked_files")]
    pub(crate) review_blocked: usize,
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

/// A read-only preview of what a profile run would copy: roots, sizes, and
/// files claimed by more than one root (later load order wins).
/// What detail a run preview computes beyond the planned operations.
#[derive(Clone, Copy)]
pub(crate) struct PlanDetail
{
    pub(crate) check_identical: bool,
    pub(crate) include_runtime: bool,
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

/// What a run does with `file` of the checked root, and where it would land.
/// The one judgment the run preview, an environment build and a VFS mount
/// plan share, so none of them deploys what a run holds back.
pub(crate) struct RunFileRoute
{
    pub(crate) decision: RunFileDecision,
    pub(crate) destination: PathBuf,
}

pub(crate) fn run_file_decision(check: &RunFileCheck<'_>, file: &Path) -> RunFileRoute
{
    let shape = if check.single_file { RootShape::SingleFile } else { RootShape::Tree };
    let relative = install_root_relative(file, check.source, shape);
    let destination = install_root_destination(file, check.source, &check.game_root.join(check.target_relative), shape);
    let decision = if crate::reporting::is_in_state_directory(&destination, check.game_root)
    {
        RunFileDecision::ManagerState
    }
    else if is_runtime_layer_file(file) && !check.include_runtime
    {
        RunFileDecision::Runtime
    }
    else if is_save_file(file, check.game_root)
    {
        RunFileDecision::Save
    }
    else if paths_equal_ignore_case(file, &destination)
    {
        RunFileDecision::InPlace
    }
    // Skip patterns name where the run places a file.
    else if should_skip_file(check.policy.skip, &check.target_relative.join(&relative))
    {
        RunFileDecision::Skipped
    }
    else if !destination_winner_allows(check.policy, &destination, check.game_root)
    {
        RunFileDecision::Suppressed
    }
    else
    {
        RunFileDecision::Copy
    };
    return RunFileRoute { decision, destination };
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

/// What a run does with one file of an install root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunFileDecision
{
    /// Copied into the game folder.
    Copy,
    /// Lands in the manager's own state folder, which no mod writes.
    ManagerState,
    /// A loader proxy DLL or game executable: installed only through the
    /// reviewed bootstrap flow (an environment build includes it).
    Runtime,
    /// Save data, which belongs in the user's save folder.
    Save,
    /// The source already is the destination (an adopted identity root).
    InPlace,
    /// Held back by the profile's `skip_files`.
    Skipped,
    /// Another mod's `winners` claim takes the destination.
    Suppressed,
}

/// One install root's files, judged under a profile's rules.
pub(crate) struct RunFileCheck<'a>
{
    pub(crate) policy: &'a CopyPolicy<'a>,
    pub(crate) game_root: &'a Path,
    pub(crate) source: &'a Path,
    /// The root's target, relative to the game root.
    pub(crate) target_relative: &'a Path,
    pub(crate) single_file: bool,
    pub(crate) include_runtime: bool,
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
            let target_relative = path_from_package_root(&root.target)?;
            let target_root = game_root.join(&target_relative);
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
                let check = RunFileCheck {
                    policy: &policy,
                    game_root,
                    source: &source,
                    target_relative: &target_relative,
                    single_file,
                    include_runtime,
                };
                planned_files.retain(|file| {
                    let RunFileRoute { decision, destination } =
                        run_file_decision(&check, file);
                    match decision
                    {
                        RunFileDecision::Copy => return true,
                        RunFileDecision::Runtime => plan.files.runtime += 1,
                        RunFileDecision::Save => plan.files.save += 1,
                        RunFileDecision::ManagerState => plan.files.manager_state += 1,
                        RunFileDecision::InPlace => {
                            plan.files.already_present += 1;
                            plan.in_place.push(destination);
                        }
                        RunFileDecision::Skipped => plan.files.skipped += 1,
                        RunFileDecision::Suppressed => plan.files.suppressed += 1,
                    }
                    return false;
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
