//! Importing a package into the library: analysis, review approval and Vortex downloads.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    SanAndreasModUi,
    TaskResult,
};
use super::{PathBuf, clear_archive_password, set_archive_password, CommandOptions, BTreeSet, acquire_run_lock, import_package_with_options, OptionSelection, RootRefresh, analyze_package_with_options, AnalyzeOptions, import_mod_id, set_mod_config_review, Path, PackageReport, AppError, readme_proposals_from_report, import_vortex_downloads, VortexImportOptions};

impl SanAndreasModUi
{
    pub(in crate::ui) fn import_package(&mut self, ctx: &egui::Context)
    {
        let trimmed_package = self.inputs.import_path.trim();
        let package = PathBuf::from(trimmed_package);
        if package.as_os_str().is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let profile = self.selected_profile.to_owned();
        let game_root = self.game_root();
        let include_all_options = self.inputs.include_all_options;
        // Process-local password for encrypted archives; never persisted.
        if self.inputs.archive_password.is_empty()
        {
            clear_archive_password();
        }
        else
        {
            set_archive_password(self.inputs.archive_password.clone());
        }
        // Extraction + copy into the library can be slow; run it off the UI thread.
        self.spawn_task(ctx, "importing package", move || {
            let options = CommandOptions {
                game_root: game_root.clone(),
                profile,
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            // Serialize with runs/cleanup so an import cannot race a materialize.
            let import_result = acquire_run_lock(&game_root)
                .and_then(|_lock| {
                    import_package_with_options(
                        &package,
                        &options,
                        if include_all_options
                        {
                            OptionSelection::IncludeAll
                        }
                        else
                        {
                            OptionSelection::DeclaredOnly
                        },
                        RootRefresh::Keep,
                    )
                });
            TaskResult::Import(import_result)
        });
    }
}

impl SanAndreasModUi
{
    pub(in crate::ui) fn analyze_package(&mut self, ctx: &egui::Context)
    {
        let trimmed_package = self.inputs.import_path.trim();
        let package = PathBuf::from(trimmed_package);
        if package.as_os_str().is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let game_root = self.game_root();
        let deep = self.inputs.deep_inspect;
        // Hand the password to the 7-Zip backend for this process only. It is
        // never written to disk or logs.
        if self.inputs.archive_password.is_empty()
        {
            clear_archive_password();
        }
        else
        {
            set_archive_password(self.inputs.archive_password.clone());
        }
        // Listing/reading an archive can be slow; run it off the UI thread.
        self.spawn_task(ctx, "reviewing package", move || {
            let analysis_result = analyze_package_with_options(
                &package,
                &game_root,
                AnalyzeOptions {
                    deep,
                },
            );
            TaskResult::Analyze(analysis_result.map(Box::new))
        });
    }

    /// Approve the imported `mod.json` for the package under review so a shape
    /// that requires review can run. Writes only the `review` field.
    pub(in crate::ui) fn approve_reviewed_mod(&mut self)
    {
        let package = self.inputs.import_path.trim();
        if package.is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let mod_id = import_mod_id(&self.game_root(), &PathBuf::from(package));
        match set_mod_config_review(&self.game_root(), &mod_id, crate::model::ReviewState::Approved)
        {
            Ok(path) => self.record_review_approval(&mod_id, &path),
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui::actions) fn record_review_approval(&mut self, mod_id: &str, path: &Path)
    {
        self.last_error = None;
        self.status = format!("approved review for {mod_id}");
        self.summaries.analysis = Some(format!(
            "{}; review approved ({})",
            self.summaries.analysis.take().unwrap_or_default(),
            path.display()
        ));
        self.refresh();
    }

    pub(in crate::ui) fn apply_analysis(&mut self, result: Result<PackageReport, AppError>)
    {
        match result
        {
            Ok(report) => self.after_analysis_success(report),
            Err(err) => {
                self.readme_proposals.clear();
                self.summaries.analysis = None;
                self.record_error(err);
            }
        }
    }
    pub(in crate::ui::actions) fn after_analysis_success(&mut self, report: PackageReport)
    {
        self.last_error = None;
        self.readme_proposals = readme_proposals_from_report(&report);
        let nested = if report.nested.is_empty()
        {
            String::new()
        }
        else
        {
            format!(", {} nested archives", report.nested.len())
        };
        self.summaries.analysis = Some(format!(
            "{} entries, {} install candidates, {} readmes, {} readme proposals, {} risks{}",
            report.entries.len(),
            report.install_candidates.len(),
            report.readmes.len(),
            self.readme_proposals.len(),
            report.risks.len(),
            nested
        ));
        self.status = format!(
            "{} entries, {} install candidates, {} readmes, {} risks{}",
            report.entries.len(),
            report.install_candidates.len(),
            report.readmes.len(),
            report.risks.len(),
            nested
        );
    }
}

impl SanAndreasModUi
{

    /// Import this game's Vortex downloads in the background. The game bucket
    /// is mapped from the adapter; archives stay in Vortex's downloads folder.
    pub(in crate::ui) fn import_vortex_downloads_now(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        self.spawn_task(ctx, "importing Vortex downloads", move || {
            let import_vortex_downloads_value = import_vortex_downloads(
                &game_root,
                &VortexImportOptions::default(),
            );
            TaskResult::VortexImported(import_vortex_downloads_value)
        });
    }
}
