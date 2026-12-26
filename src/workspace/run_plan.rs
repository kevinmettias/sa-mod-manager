use crate::prelude::*;

mod file_decision;
mod profile_preview;

pub(crate) use self::file_decision::{RunFileCheck, RunFileDecision, RunFileRoute, run_file_decision};
use self::profile_preview::collect_run_plan_with_options;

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
    /// The install root the file came through: a folder, or the file itself
    /// when the root is a single file.
    pub(crate) root: PathBuf,
    pub(crate) source: PathBuf,
    pub(crate) destination: PathBuf,
}

impl RunPlanPlacement
{
    /// The folder `source` is named from when a deployment strategy is asked
    /// about it, as a run names it.
    pub(crate) fn source_folder(&self) -> &Path
    {
        if self.root != self.source
        {
            return &self.root;
        }
        return crate::reporting::containing_directory(&self.source);
    }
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

#[cfg(test)]
mod tests;
#[cfg(test)]
mod non_ascii_case_tests;
