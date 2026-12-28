//! What an import would bring, told before anything is written: every file with its
//! place in the game, the options, the texts and what is left to do by hand.

use super::{AppError, CommandOptions, OptionSelection, PackageOption, PackageReport, Path, PreparedImport, earlier_reading_id, options_of, prepare_import_with_id, refuse_foreign_id_takeover, state_directory};
use crate::model::{ManualPayload, ReadmeDocument, ReadmeInsight, ReadmeInstruction};
use crate::planning::{IndexedMod, ModFile, files_of_package};
use crate::prelude::{EffectiveDisplay, InstallPlan, ModConfigJson, ModInstallRootJson, PathBuf, normalize_path};

/// How the plan begins to tell which texts of a package it followed.
const READING_STARTS: [&str; 5] = ["readme instruction ", "readme mentions ", "readme places ", "readme rules out ", "using explicit "];

/// What the plan says where a package has parts to choose from. The options of the
/// outline show them, and name no command.
const CHOICE_WORDS: [&str; 4] = ["include one", "is a selectable option", "edition folders are one choice", "an option folder"];

/// A package as the library would keep it.
pub struct PackageOutline
{
    /// The id that the mod gets.
    pub mod_id: String,
    /// The name and the texts that the package itself has for the mod.
    pub display: EffectiveDisplay,
    pub files: Vec<ModFile>,
    pub options: Vec<PackageOption>,
    pub texts: Vec<ReadmeDocument>,
    /// What another tool has to put into the game.
    pub steps: Vec<ManualPayload>,
    pub instructions: Vec<ReadmeInstruction>,
    pub insights: Vec<ReadmeInsight>,
    /// What to look at, in words.
    pub warnings: Vec<String>,
    /// How the package was read: which of its texts were followed, and why others were not.
    pub notes: Vec<String>,
    /// Whether somebody has to agree to it before a run.
    pub needs_review: bool,
    /// Whether the library has the mod already, so that an import replaces it.
    pub is_known: bool,
}

/// Read a package the way an import does, with the same refusals, and write nothing.
/// The parts that `options` includes are taken; with none of them named and
/// `choice` not exact, those that were chosen for the mod earlier.
pub fn outline_package(package: &Path, options: &CommandOptions, choice: OptionSelection) -> Result<PackageOutline, AppError>
{
    let package = &crate::reporting::absolute_path(package.to_path_buf());
    let earlier_id = earlier_reading_id(&options.game_root, package);
    let prepared = prepare_import_with_id(package, options, choice, earlier_id.as_deref())?;
    let mod_id = &prepared.plan.package_id;
    super::super::live_package::refuse_live_reimport(&options.game_root, package, mod_id)?;
    if earlier_id.is_none()
    {
        refuse_foreign_id_takeover(&options.game_root, package, mod_id)?;
    }
    let config_path = state_directory(&options.game_root).join("mods").join(mod_id).join("mod.json");
    return Ok(outline_of(prepared, &options.game_root, config_path.is_file()));
}

fn outline_of(prepared: PreparedImport, game_root: &Path, is_known: bool) -> PackageOutline
{
    let PreparedImport { report, plan } = prepared;
    let kept = IndexedMod {
        id: plan.package_id.clone(),
        source_root: PathBuf::new(),
        roots: planned_roots(&plan),
        skip_files: Vec::new(),
    };
    let files = files_of_package(game_root, &kept, &report.entries);
    let steps = super::super::manual_steps::final_manual_payloads(&report, &plan);
    let mut warnings: Vec<String> = plan.selection_warnings.iter().chain(&plan.warnings).chain(&report.risks).cloned().collect();
    let mut told = std::collections::BTreeSet::new();
    warnings.retain(|warning| return told.insert(warning.clone()));
    // Left out parts are told as options, and what applies to a command is not for the reader of this.
    let (notes, warnings) = warnings.into_iter().filter(|text| return !is_about_choice(text)).partition(|text| return is_about_reading(text));
    return PackageOutline {
        display: display_of(&plan.package_id, &report, game_root),
        options: options_of(&report, &files),
        files,
        steps,
        warnings,
        notes,
        needs_review: report.shape.as_ref().is_some_and(|shape| return shape.is_review_required()),
        is_known,
        mod_id: plan.package_id,
        texts: report.readme_documents,
        instructions: report.readme_instructions,
        insights: report.readme_insights,
    };
}

/// Whether the text tells how the package was understood, which nobody has to act on.
fn is_about_reading(text: &str) -> bool
{
    return READING_STARTS.iter().any(|start| return text.starts_with(start)) || text.contains("-bit build matches the game's executable");
}

/// Whether the text only says that there are parts to choose from, or which were left out.
fn is_about_choice(text: &str) -> bool
{
    return text.starts_with("optional source skipped") || CHOICE_WORDS.iter().any(|words| return text.contains(words));
}

/// The install roots that an import writes for this plan.
fn planned_roots(plan: &InstallPlan) -> Vec<ModInstallRootJson>
{
    return plan
        .operations
        .iter()
        .map(|operation| ModInstallRootJson {
            source: operation.source_root.clone(),
            target: super::super::mod_config::install_root_target(plan, operation),
            kind: operation.target_kind.to_string(),
            enabled: true,
            optional: operation.optional,
        })
        .collect();
}

/// The name, the author and the texts that the mod has from its package alone.
fn display_of(mod_id: &str, report: &PackageReport, game_root: &Path) -> EffectiveDisplay
{
    let config = ModConfigJson {
        id: mod_id.to_string(),
        package: report.package.clone(),
        package_metadata: report.package_metadata.clone(),
        ..ModConfigJson::default()
    };
    let texts = || {
        return report
            .readme_documents
            .iter()
            .map(|document| {
                let name = document.path.rsplit(['/', '\\']).next().unwrap_or(&document.path);
                return (name.to_string(), document.text.clone());
            })
            .collect();
    };
    let record = super::super::display_meta::record_from_texts(&config, texts, None);
    return super::super::effective_display(&state_directory(game_root), &config, Some(&record), None);
}
