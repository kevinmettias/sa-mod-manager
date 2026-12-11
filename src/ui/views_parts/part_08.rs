/// Thumbnail size and panel-rows used by the mod-details window.
const THUMBNAIL_WIDTH: f32 = 220.0;
const THUMBNAIL_HEIGHT: f32 = 150.0;
const MOD_CONFIG_ROWS: usize = 6;
const MIN_PROVIDERS: usize = 2;
const CONFIDENCE_PERCENT: f32 = 100.0;
const HALF: f32 = 2.0;

/// Option groups the import detected: the content is installed only when a
/// group is chosen at import, so the mod's roots alone can look incomplete.
fn mod_details_option_groups(ui: &mut egui::Ui, options: &[String])
{
    if options.is_empty()
    {
        return;
    }
    ui.separator();
    ui.strong("Option groups");
    ui.weak("Choose one at import (--include); their content is not installed otherwise.");
    for line in option_tree_lines(options)
    {
        ui.monospace(line);
    }
}

/// Readme load-after constraints the solver consumes, with their evidence.
fn mod_details_readme_order(ui: &mut egui::Ui, order: &[ReadmeOrderEntry])
{
    if order.is_empty()
    {
        return;
    }
    ui.separator();
    ui.strong("Readme load order");
    for entry in order
    {
        ui.monospace(format!("{} `{}`", entry.kind, entry.target))
            .on_hover_text(&entry.evidence);
    }
}

/// Notes recorded at import: risks, context hints and readme insights.
fn mod_details_analysis_notes(ui: &mut egui::Ui, notes: &[String])
{
    if notes.is_empty()
    {
        return;
    }
    ui.separator();
    egui::CollapsingHeader::new(format!("Analysis notes ({})", notes.len()))
        .id_salt("mod_analysis_notes")
        .default_open(false)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for note in notes
                    {
                        ui.monospace(note);
                    }
                });
        });
}

struct StepChoice
{
    provider: Option<String>,
    cleared: bool,
}

impl SanAndreasModUi
{
    /// The per-mod info window (MO2's Mod Info dialog): Files / Conflicts / Install
    /// roots / Readme for one mod. Shown as a floating, closable window.
    pub(super) fn mod_details_window(&mut self, ctx: &egui::Context)
    {
        let Some((id, mut tab, needs_versions)) = self.mod_info.as_ref().map(|details| {
            (
                details.id.clone(),
                details.tab,
                details.tab == ModDetailsTab::Versions && details.versions.is_none(),
            )
        }) else {
            return;
        };
        if needs_versions
        {
            self.load_mod_versions(&id);
        }
        let page_url = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.update_source.as_ref())
            .and_then(|source| source.page_url.clone())
            .filter(|url| url.starts_with("https://") || url.starts_with("http://"));
        let update = self
            .content
            .updates
            .as_ref()
            .and_then(|map| map.get(&id))
            .cloned();
        let update_source = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.update_source.clone());
        let source_kind = update_source.as_ref().map(|source| source.kind.clone());
        let source_confirmed = update_source
            .as_ref()
            .map(|source| source.confirmed)
            .unwrap_or(false);
        let compat = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.game_compatibility.clone())
            .map(|compatibility| (compatibility.origin, compatibility.confirmed));
        let mut open = true;
        let details_title = self.mod_display(&id).title;
        egui::Window::new(format!("Mod: {details_title}"))
            .id(egui::Id::new("mod_details_window"))
            .open(&mut open)
            .resizable(true)
            .default_size([MOD_CONFIG_PANEL_HEIGHT, MOD_CONFIG_PANEL_WIDTH])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut tab, ModDetailsTab::Overview, "Overview");
                    ui.selectable_value(&mut tab, ModDetailsTab::Files, "Files");
                    ui.selectable_value(&mut tab, ModDetailsTab::Conflicts, "Conflicts");
                    ui.selectable_value(&mut tab, ModDetailsTab::Roots, "Install roots");
                    ui.selectable_value(&mut tab, ModDetailsTab::Versions, "Versions");
                    ui.selectable_value(&mut tab, ModDetailsTab::Steps, "Manual steps");
                    ui.selectable_value(&mut tab, ModDetailsTab::Readme, "Readme");
                    ui.selectable_value(&mut tab, ModDetailsTab::Notes, "Notes");
                });
                ui.horizontal(|ui| {
                    if let Some(url) = page_url.as_ref()
                    {
                        if ui.link("Open page").on_hover_text(url.as_str()).clicked()
                        {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(url.clone()));
                        }
                        if ui.small_button("Copy link").clicked()
                        {
                            ui.ctx().copy_text(url.clone());
                        }
                    }
                    match &source_kind
                    {
                        None =>
                        {
                            if ui
                                .small_button("Detect source")
                                .on_hover_text(
                                    "Scan this mod's readmes and notes for a Nexus/GitHub link",
                                )
                                .clicked()
                            {
                                self.detect_update_source_now(&id);
                            }
                        }
                        Some(kind) =>
                        {
                            ui.weak(format!(
                                "source: {kind}{}",
                                if source_confirmed { "" } else { " (unconfirmed)" }
                            ));
                            if !source_confirmed
                                && ui
                                    .small_button("Confirm")
                                    .on_hover_text(
                                        "Allow update checks to query this source",
                                    )
                                    .clicked()
                            {
                                self.confirm_source_for_mod(&id);
                            }
                        }
                    }
                    match &compat
                    {
                        None =>
                        {
                            if ui
                                .small_button("Detect compat")
                                .on_hover_text(
                                    "Read the mod's readmes for game-version statements \
                                     (stored unconfirmed, warn-only)",
                                )
                                .clicked()
                            {
                                self.detect_mod_compat(&id);
                            }
                        }
                        Some((origin, confirmed)) =>
                        {
                            ui.weak(format!(
                                "compat: {origin}{}",
                                if *confirmed { "" } else { " (unconfirmed)" }
                            ));
                            if ui
                                .small_button("Clear compat")
                                .on_hover_text("Remove the stored game-version ranges")
                                .clicked()
                            {
                                self.clear_mod_compat(&id);
                            }
                        }
                    }
                    if let Some(badge) = &update
                    {
                        if badge.own
                        {
                            let color = ui.visuals().warn_fg_color;
                            ui.colored_label(
                                color,
                                format!(
                                    "Update available{}",
                                    badge
                                        .latest
                                        .as_ref()
                                        .map(|latest| format!(": {latest}"))
                                        .unwrap_or_default()
                                ),
                            );
                            if ui
                                .button("Update…")
                                .on_hover_text(
                                    "Review this mod's update plan, then download and re-import it",
                                )
                                .clicked()
                            {
                                self.plan_update_mod(&id);
                            }
                        }
                        if !badge.dependencies.is_empty()
                        {
                            ui.weak(format!(
                                "Dependency updates: {}",
                                badge.dependencies.join(", ")
                            ));
                        }
                    }
                });
                ui.separator();
                match tab
                {
                    ModDetailsTab::Overview => self.mod_details_overview_tab(ui, &id),
                    ModDetailsTab::Files => self.mod_details_files_tab(ui),
                    ModDetailsTab::Conflicts => self.mod_details_conflicts_tab(ui, &id),
                    ModDetailsTab::Roots => self.mod_details_roots_tab(ui, &id),
                    ModDetailsTab::Versions => self.mod_details_versions_tab(ui, &id),
                    ModDetailsTab::Steps => self.mod_details_steps_tab(ui, &id),
                    ModDetailsTab::Readme => self.mod_details_readme_tab(ui, &id),
                    ModDetailsTab::Notes => self.mod_details_notes_tab(ui, &id),
                }
            });
        if let Some(info) = self.mod_info.as_mut()
        {
            info.tab = tab;
        }
        if !open
        {
            self.mod_info = None;
        }
    }

    fn mod_details_overview_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let display = self.mod_display(id);
        let texture = display
            .thumbnail_path
            .as_deref()
            .and_then(|path| self.thumbnails.get_or_load(ui.ctx(), path))
            .map(|texture| texture.id());
        ui.horizontal(|ui| {
            if let Some(texture) = texture
            {
                let size = egui::vec2(THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT);
                let sized = egui::load::SizedTexture::new(texture, size);
                ui.add(egui::Image::new(sized));
            }
            ui.vertical(|ui| {
                ui.heading(&display.title);
                if let Some(author) = display.author.as_deref()
                {
                    ui.label(format!("by {author}"));
                }
                if let Some(version) = display.version.as_deref()
                {
                    ui.weak(format!("version {version}"));
                }
                if let Some(url) = display.page_url.as_deref()
                {
                    if ui.link("Open page").on_hover_text(url).clicked()
                    {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(url.to_string()));
                    }
                }
                if let Some(summary) = display.summary.as_deref()
                {
                    ui.label(summary);
                }
            });
        });
        ui.horizontal(|ui| {
            if ui
                .button("Refresh metadata")
                .on_hover_text(
                    "Re-read the package/readme and, for a confirmed Nexus/GitHub source, \
                     fetch the hosted name, description and picture",
                )
                .clicked()
            {
                self.refresh_mod_metadata(ui.ctx(), id);
            }
            ui.weak(format!("source: {}", display.title_source));
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(MOD_CONFIG_PANEL_HEIGHT / HALF)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(description) = display.description.as_deref()
                {
                    ui.label(egui::RichText::new(description));
                }
                else
                {
                    ui.weak(
                        "No description yet. Refresh metadata to read the package readme or \
                         fetched hosted page, or add one below.",
                    );
                }
            });
        ui.separator();
        let mut name = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.display_name.clone())
            .unwrap_or_default();
        let mut summary = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.summary.clone())
            .unwrap_or_default();
        let mut description = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.description.clone())
            .unwrap_or_default();
        let mut save = false;
        ui.collapsing("Edit name and description", |ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY));
            ui.label("Summary");
            ui.add(egui::TextEdit::singleline(&mut summary).desired_width(f32::INFINITY));
            ui.label("Description");
            ui.add(
                egui::TextEdit::multiline(&mut description)
                    .desired_rows(MOD_CONFIG_ROWS)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Save").clicked()
            {
                save = true;
            }
            ui.weak("Empty fields fall back to the fetched/local metadata.");
        });
        if save
        {
            self.set_mod_presentation(id, name.clone(), summary.clone(), description.clone());
            if let Some(details) = self.mod_info.as_mut()
            {
                details.edits.display_name = name;
                details.edits.summary = summary;
                details.edits.description = description;
            }
        }
    }

    fn mod_details_files_tab(&mut self, ui: &mut egui::Ui)
    {
        let Some(details) = &self.mod_info else {
            return;
        };
        match &details.source_root
        {
            Some(root) => {
                ui.weak(format!("Library: {}", root.display()));
            }
            None => {
                ui.weak("Not extracted to the library — file list unavailable.");
            }
        }
        ui.label(format!("{} files", details.files.len()));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for file in details.files.iter().take(MAX_LOG_PREVIEW_BYTES)
                {
                    ui.monospace(file);
                }
                if details.files.len() > MAX_LOG_PREVIEW_BYTES
                {
                    ui.weak(format!(
                        "{} more not shown",
                        details.files.len() - MAX_LOG_PREVIEW_BYTES
                    ));
                }
            });
    }

    /// Captured rollback versions of this mod's library source, newest first.
    /// Restoring captures the current version first, so each rollback is itself
    /// reversible.
    fn mod_details_versions_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(details) = self.mod_info.as_ref() else {
            return;
        };
        let Some(versions) = details.versions.as_ref() else {
            ui.label("Loading captured versions...");
            return;
        };
        if versions.is_empty()
        {
            ui.label(
                "No captured versions yet. One is captured before an update replaces the \
                 imported source, so old releases can be restored here.",
            );
            return;
        }
        ui.label(format!(
            "{} captured version(s); restoring captures the current version first.",
            versions.len()
        ));
        let mut restore: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for entry in versions.iter().rev()
                {
                    ui.horizontal(|ui| {
                        ui.monospace(entry.key.as_str());
                        ui.label(entry.release_version.as_deref().unwrap_or("(version unknown)"));
                        ui.weak(format!("{} files, {}", entry.files, human_bytes(entry.bytes)));
                        ui.weak(entry.reason.as_str());
                        if self.is_busy()
                        {
                            ui.add_enabled(false, egui::Button::new("Restore"));
                        }
                        else if ui
                            .button("Restore")
                            .on_hover_text("Capture the current version, then restore this one")
                            .clicked()
                        {
                            restore = Some(entry.key.clone());
                        }
                    });
                }
            });
        if let Some(key) = restore
        {
            self.request_rollback_mod(id, &key);
        }
    }

    fn mod_details_conflicts_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(index) = &self.content.index else {
            ui.label("Run Analyze content (left panel) to compute conflicts.");
            return;
        };
        let conflicts: Vec<&ContentEntry> = index
            .entries
            .iter()
            .filter(|entry| entry.is_conflict() && entry.providers.iter().any(|provider| provider == id))
            .collect();
        if conflicts.is_empty()
        {
            ui.label("None of this mod's files conflict with another enabled mod.");
            return;
        }
        // Report the same winner a run would materialize: profile `winners`
        // overrides can beat load order (or suppress every copy).
        let winners = profile_winner_map(&self.game_root(), &self.selected_profile).unwrap_or_default();
        let adapter = discover_install_at(&self.game_root()).map(|install| install.adapter);
        let mut wins = 0usize;
        let mut overwritten = 0usize;
        let mut undecided = 0usize;
        let mut protected = 0usize;
        let mut documentation = 0usize;
        for entry in &conflicts
        {
            if protected_target_kind(adapter, &entry.target).is_some()
            {
                protected += 1;
                continue;
            }
            if documentation_target(&entry.target)
            {
                documentation += 1;
                continue;
            }
            let claims = winner_claims(&winners, &entry.target);
            match pick_effective_winner(&entry.providers, &claims)
            {
                None => undecided += 1,
                Some(winner) if winner == id => wins += 1,
                Some(_) => overwritten += 1,
            }
        }
        ui.label(format!(
            "{} conflicting files: {wins} won, {overwritten} overwritten, {undecided} undecided, {protected} protected (never copied), {documentation} documentation-only",
            conflicts.len()
        ));
        if overwritten > 0
        {
            ui.weak(
                "Move this mod later in the load order to win the overwritten files, or use Keep mine to patch the values you want.",
            );
        }
        let win_color = egui::Color32::from_rgb(
            RUNNING_STATUS_RED,
            RUNNING_STATUS_GREEN,
            RUNNING_STATUS_BLUE,
        );
        let lose_color = ui.visuals().warn_fg_color;
        let preview = self
            .mod_info
            .as_ref()
            .and_then(|details| details.conflict_preview.as_ref());
        let take = if let Some((target, differences)) = preview
        {
            Self::mod_details_conflict_preview(ui, target, differences)
        }
        else
        {
            None
        };
        let mut keep: Option<String> = None;
        let mut values: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("mod_info_conflicts")
                    .striped(true)
                    .num_columns(MODLOADER_GRID_COLUMNS + 1)
                    .min_col_width(LOG_PREVIEW_GRID_MIN_COL_WIDTH)
                    .show(ui, |ui| {
                        ui.strong("File");
                        ui.strong("This mod");
                        ui.strong("Winner");
                        ui.strong("");
                        ui.end_row();
                        for entry in &conflicts
                        {
                            let claims = winner_claims(&winners, &entry.target);
                            let winner = pick_effective_winner(&entry.providers, &claims);
                            ui.monospace(&entry.target);
                            let wins = winner.as_deref() == Some(id);
                            let protected = protected_target_kind(adapter, &entry.target).is_some();
                            let documentation = documentation_target(&entry.target);
                            if wins
                            {
                                ui.colored_label(win_color, "wins");
                            }
                            else if protected
                            {
                                ui.colored_label(lose_color, "protected");
                            }
                            else if documentation
                            {
                                ui.colored_label(lose_color, "documentation");
                            }
                            else
                            {
                                ui.colored_label(lose_color, "overwritten");
                            }
                            ui.label(
                                winner.clone().unwrap_or_else(|| "none (winner override)".to_string()),
                            );
                            // A win needs no patch; protected and documentation
                            // targets have no functional value to patch.
                            let patching_does_nothing = wins || protected || documentation;
                            if patching_does_nothing
                            {
                                ui.label("");
                            }
                            else
                            {
                                ui.horizontal(|ui| {
                                    let keep_clicked = ui
                                        .small_button("Keep mine")
                                        .on_hover_text(
                                            "Write this mod's differing values as a profile patch that runs after all copies",
                                        )
                                        .clicked();
                                    if keep_clicked
                                    {
                                        keep = Some(entry.target.clone());
                                    }
                                    let values_clicked = ui
                                        .small_button("Values")
                                        .on_hover_text(
                                            "Show the keyed lines this mod sets that the winner overrides",
                                        )
                                        .clicked();
                                    if values_clicked
                                    {
                                        values = Some(entry.target.clone());
                                    }
                                });
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(target) = keep
        {
            self.keep_conflict_values(id, &target);
        }
        if let Some(target) = values
        {
            self.load_conflict_values(id, &target);
        }
        if let Some((target, line_text, section)) = take
        {
            self.keep_conflict_line(&target, &line_text, section.as_deref());
        }
    }

    /// Inline evidence for one conflicted file: the keyed lines this mod sets
    /// that the winner overrides, capped so a large token table cannot flood
    /// the tab while it stays readable at a glance. Returns the line whose
    /// "Take mine" button was clicked as `(target, line text, section)`.
    fn mod_details_conflict_preview(
        ui: &mut egui::Ui,
        target: &str,
        differences: &[ProviderDifference],
    ) -> Option<(String, String, Option<String>)>
    {
        ui.separator();
        ui.strong(format!("This mod's values in {target}"));
        let mut take: Option<(String, String, Option<String>)> = None;
        let mut shown = 0;
        for difference in differences
        {
            for pair in pair_lines_by_key(&difference.winner_lines, &difference.loser_lines)
            {
                let (Some(winner), Some(loser)) = (&pair.winner, &pair.loser) else {
                    continue;
                };
                if shown == MOD_CONFLICT_PREVIEW_PAIRS
                {
                    ui.weak(format!(
                        "capped at {MOD_CONFLICT_PREVIEW_PAIRS} lines; `conflicts --diff` shows the rest"
                    ));
                    return take;
                }
                let key = key_value_of_line(&loser.text)
                    .map(|(key, _)| key)
                    .unwrap_or_else(|| loser.text.trim().to_string());
                let label = match &loser.section
                {
                    Some(section) => format!("[{section}] {key}"),
                    None => key,
                };
                ui.horizontal(|ui| {
                    let take_clicked = ui
                        .small_button("Take mine")
                        .on_hover_text(
                            "Keep this line's value as a profile patch applied after all copies",
                        )
                        .clicked();
                    if take_clicked
                    {
                        take = Some((
                            target.to_string(),
                            loser.text.clone(),
                            loser.section.clone(),
                        ));
                    }
                    ui.monospace(format!(
                        "override `{label}`: winner L{} {} / mine L{} {}",
                        winner.line, winner.text, loser.line, loser.text
                    ));
                });
                shown += 1;
            }
        }
        if shown == 0
        {
            let identical = !differences.is_empty()
                && differences
                    .iter()
                    .all(|difference| difference.comparison == "identical");
            if identical
            {
                ui.weak(
                    "This mod's copy is byte-identical to the winner — nothing is overridden to keep.",
                );
            }
            else
            {
                ui.weak(
                    "No keyed line differs on both sides for this mod; `conflicts --diff` shows one-sided and comment/ordering differences.",
                );
            }
        }
        return take;
    }

    fn mod_details_roots_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(item) = self.state.mods.iter().find(|item| item.config.id == id) else {
            ui.label("Mod not found in the library.");
            return;
        };
        ui.monospace(format!("package: {}", item.config.package.display()));
        if let Some(source_root) = &item.config.source_root
        {
            ui.monospace(format!("library: {}", source_root.display()));
        }
        mod_details_option_groups(ui, &item.config.available_options);
        mod_details_readme_order(ui, &item.config.readme_order);
        Self::mod_details_screenshots(ui, item);
        let compose_targets = self
            .mod_info
            .as_ref()
            .map(|details| details.compose_targets.clone())
            .unwrap_or_default();
        Self::mod_details_compose_targets(
            ui,
            &item.config.id,
            &self.selected_profile,
            &compose_targets,
        );
        ui.separator();
        if item.config.install_roots.is_empty()
        {
            ui.label("No install roots detected for this mod.");
            return;
        }
        egui::Grid::new("mod_info_roots")
            .striped(true)
            .num_columns(CONTENT_GRID_COLUMNS)
            .min_col_width(LOG_PREVIEW_GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                ui.strong("Source");
                ui.strong("Target");
                ui.strong("Kind");
                ui.strong("On");
                ui.end_row();
                for root in &item.config.install_roots
                {
                    ui.monospace(&root.source);
                    ui.monospace(&root.target);
                    ui.label(&root.kind);
                    ui.label(if root.enabled { "yes" } else { "no" });
                    ui.end_row();
                }
            });
    }

    /// External-tool steps: files a run never copies, with the tool that
    /// applies them, an alternative-installer choice group, and the readme
    /// line that names them.
    fn mod_details_steps_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(item) = self.state.mods.iter().find(|item| item.config.id == id) else {
            ui.label("Mod not found in the library.");
            return;
        };
        let payloads = &item.config.manual_payloads;
        if payloads.is_empty()
        {
            ui.label("No external-tool steps for this mod.");
            return;
        }
        ui.weak("Files a run never copies; apply each with the tool it names.");
        let mut load_shared = false;
        if ui
            .button("External-tool writes")
            .on_hover_text(
                "Read the OpenIV manifests for this profile and list every game file this mod's steps declare they write",
            )
            .clicked()
        {
            load_shared = true;
        }
        let choice_color = ui.visuals().warn_fg_color;
        let peers = self
            .mod_info
            .as_ref()
            .map(|details| &details.manual_step_peers);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for payload in payloads
                {
                    ui.monospace(&payload.path);
                    ui.label(format!("{} — {}", payload.tool, payload.reason));
                    let peer_key = payload.path.to_ascii_lowercase();
                    if let Some(providers) = peers.and_then(|peers| peers.get(&peer_key))
                    {
                        let others: Vec<&str> = providers
                            .iter()
                            .map(String::as_str)
                            .filter(|provider| *provider != id)
                            .collect();
                        if !others.is_empty()
                        {
                            ui.colored_label(
                                choice_color,
                                format!(
                                    "shared with {} (apply one)",
                                    others.join(", ")
                                ),
                            );
                        }
                    }
                    if let Some(group) = &payload.choice_group
                    {
                        ui.colored_label(choice_color, format!("choice: {group} (apply one)"));
                    }
                    if let Some(evidence) = &payload.readme_evidence
                    {
                        ui.weak(evidence);
                    }
                    ui.separator();
                }
            });
        if load_shared
        {
            self.load_step_targets(id);
        }
        let mut apply_click: Option<(String, String)> = None;
        let mut clear_click: Option<String> = None;
        let mut suggest_click = false;
        let shared = self
            .mod_info
            .as_ref()
            .and_then(|details| details.step_targets.as_ref());
        if let Some(targets) = shared
        {
            ui.separator();
            if targets.is_empty()
            {
                ui.weak("No external-tool step declares a game file to write.");
                return;
            }
            ui.horizontal(|ui| {
                ui.strong(format!(
                    "{} game file(s) written by this mod's external steps",
                    targets.len()
                ));
                suggest_click = ui
                    .small_button("Use load-order defaults")
                    .on_hover_text(
                        "Record the enabled mod latest in load order (what a file copy would keep) for every undecided shared external-tool target in this profile",
                    )
                    .clicked();
            });
            egui::ScrollArea::vertical()
                .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for target in targets
                    {
                        let others: Vec<&str> = target
                            .providers
                            .iter()
                            .map(String::as_str)
                            .filter(|provider| *provider != id)
                            .collect();
                        let decision = target
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        let also = if others.is_empty()
                        {
                            String::new()
                        }
                        else
                        {
                            format!(" (also: {})", others.join(", "))
                        };
                        ui.monospace(format!("{}{also}{decision}", target.target));
                        let choice = Self::mod_details_step_choice_row(ui, target);
                        let provider = choice.provider;
                        let cleared = choice.cleared;
                        if provider.is_some()
                        {
                            apply_click =
                                provider.map(|provider| (target.target.clone(), provider));
                        }
                        if cleared
                        {
                            clear_click = Some(target.target.clone());
                        }
                    }
                });
        }
        if let Some((target, provider)) = apply_click
        {
            self.choose_step_provider(&target, &provider, id);
        }
        if let Some(target) = clear_click
        {
            self.clear_step_provider(&target, id);
        }
        if suggest_click
        {
            self.suggest_step_defaults(id);
        }
    }

    /// Provider buttons for one shared target: "apply <mod>" per provider and a
    /// clear button when a decision is recorded. Returns the provider clicked
    /// and whether the decision was cleared.
    fn mod_details_step_choice_row(
        ui: &mut egui::Ui,
        target: &ManualStepTarget,
    ) -> StepChoice
    {
        // Only a target several mods write can have a choice; a
        // single-provider row is information, not a conflict.
        if target.providers.len() < MIN_PROVIDERS
        {
            return StepChoice { provider: None, cleared: false };
        }
        let mut provider_clicked: Option<String> = None;
        let mut clear_clicked = false;
        ui.horizontal(|ui| {
            for provider in &target.providers
            {
                let chosen = target
                    .chosen
                    .as_deref()
                    .map(|current| current.eq_ignore_ascii_case(provider))
                    .unwrap_or(false);
                let label = if chosen { format!("✓ {provider}") } else { format!("apply {provider}") };
                let clicked = ui.small_button(label).clicked();
                if clicked
                {
                    provider_clicked = Some(provider.clone());
                }
            }
            if target.chosen.is_some()
            {
                let clicked = ui.small_button("clear").clicked();
                if clicked
                {
                    clear_clicked = true;
                }
            }
        });
        return StepChoice { provider: provider_clicked, cleared: clear_clicked };
    }

    /// The mod's content targets in the selected profile: tick any to build a
    /// `compose` command for the selection, or copy a single target's
    /// arguments. The selection is kept in egui memory per mod, so it survives
    /// tab switches without a frame-time recompute.
    fn mod_details_compose_targets(
        ui: &mut egui::Ui,
        mod_id: &str,
        profile: &str,
        targets: &[String],
    )
    {
        if targets.is_empty()
        {
            return;
        }
        ui.separator();
        let memory_id = egui::Id::new(("mod_compose_selection", mod_id));
        let mut selected: BTreeSet<String> = ui
            .data(|data| data.get_temp::<BTreeSet<String>>(memory_id))
            .unwrap_or_default();
        let skip_id = egui::Id::new(("mod_compose_skip", mod_id));
        let mut skip_text: String = ui
            .data(|data| data.get_temp::<String>(skip_id))
            .unwrap_or_default();
        egui::CollapsingHeader::new(format!("Compose assets ({})", targets.len()))
            .id_salt("mod_compose_targets")
            .default_open(false)
            .show(ui, |ui| {
                ui.weak(
                    "Tick targets to copy one `compose` command for the selection,                      or copy a single target's arguments.",
                );
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut skip_text)
                        .hint_text("skip patterns (comma-separated)"),
                );
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for target in targets
                        {
                            ui.horizontal(|ui| {
                                let mut ticked = selected.contains(target);
                                if ui.checkbox(&mut ticked, "").changed()
                                {
                                    if ticked
                                    {
                                        selected.insert(target.clone());
                                    }
                                    else
                                    {
                                        selected.remove(target);
                                    }
                                }
                                if ui.small_button("copy take").clicked()
                                {
                                    ui.ctx().copy_text(format!(
                                        "--take \"{target}\" --from {mod_id}"
                                    ));
                                }
                                ui.monospace(target);
                            });
                        }
                    });
                if selected.is_empty()
                {
                    ui.weak("Select targets to copy a compose command.");
                    return;
                }
                ui.horizontal(|ui| {
                    let chosen: Vec<String> = targets
                        .iter()
                        .filter(|target| selected.contains(*target))
                        .cloned()
                        .collect();
                    let label = format!("Copy compose command ({})", chosen.len());
                    if ui.button(label).clicked()
                    {
                        let skips: Vec<String> = skip_text
                            .split(',')
                            .map(str::trim)
                            .filter(|skip| !skip.is_empty())
                            .map(str::to_string)
                            .collect();
                        let command = compose_command_line(&chosen, mod_id, profile, &skips);
                        ui.ctx().copy_text(command);
                    }
                    if ui.small_button("clear").clicked()
                    {
                        selected.clear();
                    }
                });
            });
        ui.data_mut(|data| data.insert_temp(memory_id, selected));
        ui.data_mut(|data| data.insert_temp(skip_id, skip_text));
    }

    /// A modinfo screenshot shipped with the package (Fluffy parity). The
    /// viewer is the system image viewer: the manager opens the file instead of
    /// taking on an image-decoding dependency for one preview.
    fn mod_details_screenshots(ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let Some(source_root) = &item.config.source_root else {
            return;
        };
        for metadata in &item.config.package_metadata
        {
            let Some(screenshot) = metadata.screenshot.as_deref() else {
                continue;
            };
            let parent = metadata
                .source
                .rsplit_once('/')
                .map(|(parent, _)| parent)
                .unwrap_or("");
            let path = source_root.join(parent).join(screenshot);
            if !path.is_file()
            {
                continue;
            }
            if ui
                .button("Open screenshot")
                .on_hover_text(path.display().to_string())
                .clicked()
                && let Err(err) = std::process::Command::new("explorer").arg(&path).spawn()
            {
                log_warn!("could not open screenshot {}: {err}", path.display());
            }
        }
    }

    fn mod_details_readme_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let conflicts = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .map(|item| item.config.readme_conflicts.clone())
            .unwrap_or_default();
        if !conflicts.is_empty()
        {
            ui.strong(format!(
                "Readme-declared incompatibilities ({})",
                conflicts.len()
            ));
            ui.weak(
                "Preflight warns when another enabled mod's name or id matches one of these lines.",
            );
            for conflict in &conflicts
            {
                ui.monospace(&conflict.text).on_hover_text(&conflict.evidence);
            }
            ui.separator();
        }
        let Some(details) = &self.mod_info else {
            return;
        };
        if details.readmes.is_empty()
        {
            ui.label("No readme files found in this mod.");
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (name, text) in &details.readmes
                {
                    egui::CollapsingHeader::new(name)
                        .id_salt(name)
                        .default_open(details.readmes.len() == 1)
                        .show(ui, |ui| {
                            ui.monospace(text);
                        });
                }
            });
    }

    /// Editor for a mod's user annotations: color label, categories, and note.
    /// All mutations are deferred until after the widgets render, so `self.mod_meta`
    /// / `self.mod_info` are never borrowed while a setter (which takes `&mut self`)
    /// runs.
    fn mod_details_notes_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let meta = self.mod_meta.get(id).cloned().unwrap_or_default();
        let mut set_color: Option<Option<String>> = None;
        let mut toggle_category: Option<String> = None;
        let mut add_category = false;
        let mut save_note = false;

        ui.horizontal(|ui| {
            ui.label("Color");
            let swatch_size = egui::vec2(MOD_COLOR_SWATCH_WIDTH, MOD_COLOR_SWATCH_HEIGHT);
            for (name, color) in MOD_COLORS
            {
                let selected = meta.color.as_deref() == Some(name);
                let label = if selected { "●" } else { "  " };
                if ui
                    .add(egui::Button::new(label).fill(color).min_size(swatch_size))
                    .on_hover_text(name)
                    .clicked()
                {
                    set_color = Some(Some(name.to_string()));
                }
            }
            if ui.button("none").clicked()
            {
                set_color = Some(None);
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label("Categories");
            for category in &meta.categories
            {
                if ui
                    .button(format!("{category} ✕"))
                    .on_hover_text("Remove this category")
                    .clicked()
                {
                    toggle_category = Some(category.clone());
                }
            }
            if meta.categories.is_empty()
            {
                ui.weak("none yet");
            }
        });
        ui.horizontal(|ui| {
            if let Some(info) = self.mod_info.as_mut()
            {
                ui.add(
                    egui::TextEdit::singleline(&mut info.new_category)
                        .hint_text("new category")
                        .desired_width(CATEGORY_INPUT_WIDTH),
                );
            }
            if ui.button("Add").clicked()
            {
                add_category = true;
            }
        });

        ui.separator();
        ui.label("Note");
        if let Some(info) = self.mod_info.as_mut()
        {
            ui.add(
                egui::TextEdit::multiline(&mut info.edits.note)
                    .desired_rows(NOTE_EDITOR_ROWS)
                    .desired_width(f32::INFINITY),
            );
        }
        if ui.button("Save note").clicked()
        {
            save_note = true;
        }
        let analysis_notes: Vec<String> = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .map(|item| item.config.notes.clone())
            .unwrap_or_default();
        mod_details_analysis_notes(ui, &analysis_notes);

        if let Some(color) = set_color
        {
            self.set_mod_color(id, color);
        }
        if let Some(category) = toggle_category
        {
            self.toggle_mod_category(ModCategoryToggle { mod_id: id, category: &category });
        }
        if add_category
        {
            let category = self
                .mod_info
                .as_ref()
                .map(|info| info.new_category.trim().to_string())
                .unwrap_or_default();
            if !category.is_empty()
            {
                self.toggle_mod_category(ModCategoryToggle { mod_id: id, category: &category });
                if let Some(info) = self.mod_info.as_mut()
                {
                    info.new_category.clear();
                }
            }
        }
        if save_note
        {
            let note = self
                .mod_info
                .as_ref()
                .map(|info| info.edits.note.clone())
                .unwrap_or_default();
            self.set_mod_note(id, note);
        }
    }

    pub(super) fn import_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Import Mod");
        ui.label("Review first, then import. Medium-confidence readme matches stay visible for human judgment.");
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button("Discover installed game")
                .on_hover_text(
                    "List detected mod folders, bootstrap files and direct changes without copying",
                )
                .clicked()
            {
                self.refresh_adopt();
            }
            if self.adopt_report.is_some()
            {
                ui.label("Adopt view refreshed");
            }
        });
        if let Some(report) = &self.adopt_report
        {
            ui.collapsing(
                format!("Installed state: {} mod folder(s)", report.candidates.len()),
                |ui| {
                    for candidate in &report.candidates
                    {
                        let matched = candidate
                            .matched_mod
                            .as_deref()
                            .unwrap_or("unmatched");
                        ui.monospace(format!(
                            "{} -> {matched} ({:.0}%) {} files",
                            candidate.folder,
                            candidate.confidence * CONFIDENCE_PERCENT,
                            candidate.files
                        ));
                    }
                    ui.label(format!("Bootstrap entries: {}", report.bootstrap.len()));
                    ui.label(format!("Root ASIs: {}", report.root_asis.len()));
                    ui.label(format!("Direct candidates: {}", report.direct_changes.len()));
                },
            );
            ui.horizontal(|ui| {
                ui.label("Adopt profile name");
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.adopt)
                        .hint_text("adopted"),
                );
                ui.checkbox(&mut self.inputs.adopt_activate, "Activate");
                ui.checkbox(&mut self.inputs.adopt_merge, "Merge")
                    .on_hover_text(
                        "Add missing folders to the named profile instead of requiring a new one \
                         (the CLI's `adopt --merge`)",
                    );
                if ui
                    .button("Adopt as profile")
                    .on_hover_text(
                        "Create a profile from detected mod folders; unmatched folders become local packages that reference the live game folder",
                    )
                    .clicked()
                {
                    self.adopt_installed_state();
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Package or folder");
            let package_editor = egui::TextEdit::singleline(&mut self.inputs.import_path);
            let package_response =
                ui.add_sized([IMPORT_PATH_FIELD_WIDTH, ROW_HEIGHT], package_editor);
            if package_response.changed()
            {
                // Editing the path invalidates proposals from the last review, so
                // "Add to config" can never target a different package.
                self.clear_readme_review();
            }
            if ui
                .button("File…")
                .on_hover_text("Pick a .zip / .wrap / .7z / .rar package")
                .clicked()
            {
                self.browse_package_file();
            }
            if ui
                .button("Folder…")
                .on_hover_text("Pick an already-extracted mod folder")
                .clicked()
            {
                self.browse_package_folder();
            }
        });
        ui.label("Tip: you can also drag a package or your GTA folder onto this window.");
        ui.checkbox(
            &mut self.inputs.deep_inspect,
            "Deep inspect nested archives",
        )
        .on_hover_text("List archives inside the package and report their shapes (bounded by depth and size)");
        ui.horizontal(|ui| {
            ui.label("Password");
            ui.add_sized(
                [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.archive_password)
                    .password(true)
                    .hint_text("encrypted archive (7-Zip backend)"),
            );
            ui.weak("stays in memory only");
        });
        ui.checkbox(
            &mut self.inputs.include_all_options,
            "Include all detected option groups",
        )
        .on_hover_text("Import optional/language/settings folders too; leaves the choice recorded in mod.json");
        let idle = !self.is_busy();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(idle, egui::Button::new("Review package"))
                .on_hover_text("List entries and readmes without writing anything")
                .on_disabled_hover_text("A background task is running")
                .clicked()
            {
                self.analyze_package(ui.ctx());
            }
            if ui
                .add_enabled(idle, egui::Button::new("Import to library"))
                .on_hover_text("Extract the package into the managed library")
                .clicked()
            {
                self.import_package(ui.ctx());
            }
            if self.reviewed_mod_config_path().is_some()
                && ui
                    .button("Approve review")
                    .on_hover_text(
                        "Set review=approved in this mod's mod.json so a direct/IMG/installer-shaped package can run",
                    )
                    .clicked()
            {
                self.approve_reviewed_mod();
            }
        });
        ui.separator();
        ui.label("Supported: folders, .zip, .wrap, .7z, .rar.");
        if self.summaries.analysis.is_none()
        {
            ui.label("Use Review package to inspect files, readmes, and proposed install roots before committing it to the library.");
        }
        self.readme_proposals_panel(ui);
    }
}

impl SanAndreasModUi
{
    fn readme_proposals_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.separator();
        ui.heading("Readme Review");
        if let Some(summary) = &self.summaries.analysis
        {
            ui.label(summary);
        }
        if self.readme_proposals.is_empty()
        {
            ui.label("No readme proposals yet.");
            return;
        }
        let auto_selected = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::AutoSelected)
            .count();
        let needs_review = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::NeedsReview)
            .count();
        let warnings = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::WarningOnly)
            .count();
        ui.horizontal_wrapped(|ui| {
            stat_inline(ui, "Auto-selected", auto_selected);
            stat_inline(ui, "Needs review", needs_review);
            stat_inline(ui, "Warnings", warnings);
        });
        // A Copy proposal can only be written into a config that already exists,
        // i.e. after the package has been imported. Surface that state once so
        // each row's button can explain itself instead of failing on click.
        let imported = self
            .reviewed_mod_config_path()
            .map(|path| path.exists())
            .unwrap_or(false);
        if !imported
        {
            ui.label(
                "Import this package to the library to enable applying a proposal to its config.",
            );
        }
        let proposals = self.readme_proposals.to_vec();
        let mut accepted = None;
        egui::ScrollArea::vertical()
            .max_height(DETAILS_PANEL_MAX_HEIGHT)
            .show(ui, |ui| {
                for proposal in &proposals
                {
                    let import_state = if imported {
                        ReadmeImportState::Imported
                    } else {
                        ReadmeImportState::NotImported
                    };
                    if should_show_readme_proposal_panel(ui, proposal, import_state)
                    {
                        accepted = Some(proposal.clone());
                    }
                    ui.add_space(CARD_VERTICAL_GAP);
                }
            });
        if let Some(proposal) = accepted
        {
            self.accept_readme_proposal(&proposal);
        }
    }
}
