const GRIP_W: f32 = 18.0;
const ON_W: f32 = 26.0;
const PRIO_W: f32 = 52.0;
const MOVE_W: f32 = 54.0;
const SUBSYS_W: f32 = 78.0;
const FLAGS_W: f32 = 170.0;
const MAX_CHIPS: usize = 4;

impl SanAndreasModUi
{
    /// Presentation (name, summary, thumbnail) for every mod row, resolved
    /// before the list borrows the content caches immutably.
    fn mod_row_presentations(
        &mut self,
        ctx: &egui::Context,
        entries: &[ProfileModEntry],
    ) -> BTreeMap<String, (EffectiveDisplay, Option<egui::TextureId>, Option<PathBuf>)>
    {
        return entries
            .iter()
            .map(|entry| {
                let display = self.mod_display(&entry.id);
                let path = display.thumbnail_path.clone();
                let texture = path
                    .as_deref()
                    .and_then(|path| self.thumbnails.get_or_load(ctx, path))
                    .map(|texture| texture.id());
                (entry.id.clone(), (display, texture, path))
            })
            .collect();
    }

    pub(super) fn profile_mod_order_list(
        &mut self,
        ui: &mut egui::Ui,
        entries: &[ProfileModEntry],
        visible: Option<&std::collections::BTreeSet<String>>,
    )
    {
        let count = entries.len();
        let order_ids: Vec<String> = entries.iter().map(|entry| entry.id.clone()).collect();
        // Resolve presentation and textures before borrowing the content caches:
        // the thumbnail cache needs `&mut self`, while the caches below are held
        // immutably for the duration of the list.
        let presentations = self.mod_row_presentations(ui.ctx(), entries);
        // Per-mod content flags come from the last content scan (if any). Cheap
        // to derive from the cached index; absent until the user analyzes.
        let flags_map = self.content.index.as_ref().map(per_mod_flags);
        let overwrite_map = self.content.overwrite.as_ref();
        let game_compat_map = self.content.game_compat.as_ref();
        let updates_map = self.content.updates.as_ref();
        let overwrite_color = egui::Color32::from_rgb(
            RUNNING_STATUS_RED,
            RUNNING_STATUS_GREEN,
            RUNNING_STATUS_BLUE,
        );
        let overwritten_color = ui.visuals().warn_fg_color;
        // Subsystem badges (ModLoader / CLEO / ASI) derived from each mod's
        // install-root kinds — always shown, no content scan required.
        let subsystems: std::collections::BTreeMap<String, (bool, bool, bool)> = self
            .state
            .mods
            .iter()
            .map(|item| {
                let mut modloader = false;
                let mut cleo = false;
                let mut asi = false;
                for root in &item.config.install_roots
                {
                    match root.kind.to_ascii_lowercase().as_str()
                    {
                        "modloader" => modloader = true,
                        "cleo" | "cleo_text" | "cleo_plugin" => cleo = true,
                        "asi" | "plugin" => asi = true,
                        _ => {}
                    }
                }
                (item.config.id.clone(), (modloader, cleo, asi))
            })
            .collect();
        // Per-mod color label + note presence, snapshotted so rows read them
        // without holding a borrow on `self.mod_meta`.
        let mod_marks: std::collections::BTreeMap<String, (Option<egui::Color32>, bool)> = self
            .mod_meta
            .iter()
            .map(|(id, meta)| {
                (
                    id.clone(),
                    (
                        meta.color.as_deref().and_then(meta_color),
                        !meta.note.trim().is_empty(),
                    ),
                )
            })
            .collect();
        // A filter hides rows, which would make drag targets and priority indices
        // point at the wrong slots, so ordering is disabled while one is active.
        let reorderable = visible.is_none();
        // Deferred side effects (at most one fires per frame in practice).
        let mut activation: Option<(String, bool)> = None;
        let mut pending_removal: Option<String> = None;
        let mut reorder: Option<Vec<String>> = None;
        // (mod id, conflicts_only) for a "Show in Content" cross-link click.
        let mut focus: Option<(String, bool)> = None;
        // Mod id to open the per-mod info window for.
        let mut details: Option<String> = None;
        // Separators (labeled dividers) render only in the unfiltered, reorderable
        // view — they are organizational and reordering is off while filtering.
        let entries_len = entries.len();
        let separators = if reorderable {
            self.separators.clone()
        } else {
            Vec::new()
        };
        let collapsed = self.collapsed_separators.clone();
        let mut sep_edit = self.separator_edit.clone();
        let hidden = collapsed_hidden_indices(&separators, &collapsed, entries_len);
        // Deferred separator effects.
        let mut sep_remove: Option<String> = None;
        let mut sep_move: Option<(String, usize)> = None;
        let mut sep_collapse: Option<String> = None;
        let mut sep_rename: Option<(String, String)> = None;
        let mut sep_start_edit: Option<String> = None;
        // Fixed column widths so every row lines up as a real table; the name
        // column flexes to fill whatever the centre pane leaves.
        // Reserve for the trailing Remove/⋯ actions, inter-cell spacing, and the
        // scrollbar; underfill (a small gap) rather than overflow the row.
        let name_w = (ui.available_width()
            - GRIP_W
            - ON_W
            - PRIO_W
            - MOVE_W
            - SUBSYS_W
            - FLAGS_W
            - MOD_ROW_NAME_RESERVED_WIDTH)
            .max(MOD_ROW_NAME_MIN_WIDTH);
        profile_table_header(ui, name_w);
        ui.separator();
        if !reorderable
        {
            ui.weak("Reordering is disabled while a filter is active — clear filters to drag or renumber.");
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Reorder resolved from a completed drag (source → insertion slot).
                let mut drag_from: Option<usize> = None;
                let mut drop_to: Option<usize> = None;
                for (idx, entry) in entries.iter().enumerate()
                {
                    // Any separators anchored to this display slot render above it.
                    for sep in separators.iter().filter(|sep| sep.position == idx)
                    {
                        let outcome = render_separator_slot(
        ui,
        sep,
        SeparatorSlots {
            collapsed: &collapsed,
            sep_edit: &mut sep_edit,
            entries_len,
        },
    );
                        if let Some(value) = outcome.collapse { sep_collapse = Some(value); }
                        if let Some(value) = outcome.start_edit { sep_start_edit = Some(value); }
                        if let Some(value) = outcome.rename { sep_rename = Some(value); }
                        if let Some(value) = outcome.remove { sep_remove = Some(value); }
                        if let Some(value) = outcome.movement { sep_move = Some(value); }
                    }
                    // Skip rows hidden by the active filter, but keep `idx` tied to
                    // the full list so priority ranks stay truthful.
                    if let Some(set) = visible
                    {
                        if !set.contains(&entry.id)
                        {
                            continue;
                        }
                    }
                    // Hidden inside a collapsed separator section.
                    if hidden.contains(&idx)
                    {
                        continue;
                    }
                    // A move requested by this row via a button or the index field.
                    let mut move_to: Option<usize> = None;
                    let Some((display, thumbnail_texture, thumbnail_path)) =
                        presentations.get(&entry.id)
                    else
                    {
                        continue;
                    };
                    let display = display.clone();
                    let thumbnail_texture = *thumbnail_texture;
                    let thumbnail_initial = display
                        .title
                        .chars()
                        .next()
                        .map(|character| character.to_uppercase().to_string())
                        .unwrap_or_else(|| "?".to_string());
                    let row = ui
                        .horizontal(|ui| {
                            // Drag handle — the drag source carries this row index.
                            table_cell(ui, GRIP_W, |ui| {
                                if reorderable
                                {
                                    ui.dnd_drag_source(
                                        egui::Id::new(("mod_grip", &entry.id)),
                                        idx,
                                        |ui| {
                                            ui.label("⣿").on_hover_text("Drag to reorder");
                                        },
                                    );
                                }
                                else
                                {
                                    ui.weak("⣿");
                                }
                            });
                            table_cell(ui, ON_W, |ui| {
                                let mut enabled = entry.enabled;
                                if ui
                                    .checkbox(&mut enabled, "")
                                    .on_hover_text(
                                        "Enable or disable this mod in the current profile",
                                    )
                                    .changed()
                                {
                                    activation = Some((entry.id.clone(), enabled));
                                }
                            });
                            table_cell(ui, PRIO_W, |ui| {
                                if reorderable
                                {
                                    // 1-based priority; typing a new number moves it.
                                    let mut position = idx + 1;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut position)
                                                .range(1..=count.max(1))
                                                .speed(MOD_ROW_DRAG_SPEED),
                                        )
                                        .on_hover_text(
                                            "Priority — type a number to move this mod there",
                                        )
                                        .changed()
                                    {
                                        let target = position.clamp(1, count) - 1;
                                        if target != idx
                                        {
                                            move_to = Some(target);
                                        }
                                    }
                                }
                                else
                                {
                                    // Read-only true load-order rank while filtered.
                                    ui.monospace(format!("{:>3}", idx + 1)).on_hover_text(
                                        "Load-order position — clear filters to change",
                                    );
                                }
                            });
                            table_cell(ui, MOVE_W, |ui| {
                                if reorderable
                                {
                                    if ui
                                        .add_enabled(idx > 0, egui::Button::new("▲").small())
                                        .on_hover_text("Move up (loads earlier)")
                                        .clicked()
                                    {
                                        move_to = Some(idx - 1);
                                    }
                                    if ui
                                        .add_enabled(
                                            idx + 1 < count,
                                            egui::Button::new("▼").small(),
                                        )
                                        .on_hover_text("Move down (loads later, overwrites)")
                                        .clicked()
                                    {
                                        move_to = Some(idx + 1);
                                    }
                                }
                            });
                            table_cell(ui, MOD_THUMBNAIL_W, |ui| {
                                if let Some(texture) = thumbnail_texture
                                {
                                        let vec2_value = 
                                        egui::vec2(MOD_THUMBNAIL_IMAGE, MOD_THUMBNAIL_IMAGE);
                                    ui.add(egui::Image::new(egui::load::SizedTexture::new(
                                        texture,vec2_value,
                                    )))
                                    .on_hover_text(
                                        thumbnail_path
                                            .as_deref()
                                            .map(|path| path.display().to_string())
                                            .unwrap_or_default(),
                                    );
                                }
                                else
                                {
                                    ui.add_sized(
                                        [MOD_THUMBNAIL_IMAGE, MOD_THUMBNAIL_IMAGE],
                                        egui::Label::new(
                                            egui::RichText::new(&thumbnail_initial).strong(),
                                        ),
                                    );
                                }
                            });
                            // The mod name is itself a drag source (when ordering
                            // is allowed), so the row body — not just the ⣿ handle
                            // — can be grabbed to reorder. Truncated to the column
                            // and greyed when disabled.
                            table_cell(ui, name_w, |ui| {
                                let marks =
                                    mod_marks.get(&entry.id).copied().unwrap_or((None, false));
                                let summary = display.summary.clone();
                                // Double-click opens the Mod Info dialog. When the
                                // list is reorderable the name is also a drag
                                // source (click_and_drag), so dragging it still
                                // reorders — we feed the drag payload manually.
                                let sense = if reorderable {
                                    egui::Sense::click_and_drag()
                                } else {
                                    egui::Sense::click()
                                };
                                let mut name_response = None;
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        if let Some(color) = marks.0
                                        {
                                            ui.colored_label(color, "●")
                                                .on_hover_text("Color label");
                                        }
                                        let text = if entry.enabled {
                                            egui::RichText::new(&display.title).strong()
                                        } else {
                                            egui::RichText::new(&display.title).weak()
                                        };
                                        name_response = Some(
                                            ui.add(egui::Label::new(text).truncate().sense(sense)),
                                        );
                                        if marks.1
                                        {
                                            ui.small("📝")
                                                .on_hover_text("Has a note (see Details)");
                                        }
                                    });
                                    if let Some(summary) = summary.as_deref()
                                    {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(summary).small().weak(),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                                if let Some(name) = name_response
                                {
                                    if reorderable && name.dragged()
                                    {
                                        egui::DragAndDrop::set_payload(ui.ctx(), idx);
                                    }
                                    if name.double_clicked()
                                    {
                                        details = Some(entry.id.clone());
                                    }
                                    let mut hover = format!("{}\nid: {}", display.title, entry.id);
                                    hover.push_str(&format!(
                                        "\njson: {}",
                                        entry.config.display()
                                    ));
                                    if let Some(author) = display.author.as_deref()
                                    {
                                        hover.push_str(&format!("\nauthor: {author}"));
                                    }
                                    if let Some(version) = display.version.as_deref()
                                    {
                                        hover.push_str(&format!("\nversion: {version}"));
                                    }
                                    if let Some(summary) = display.summary.as_deref()
                                    {
                                        hover.push_str(&format!("\n\n{summary}"));
                                    }
                                    name.on_hover_text(hover);
                                }
                            });
                            // Subsystem badges (always on): which loader systems
                            // this mod installs into.
                            table_cell(ui, SUBSYS_W, |ui| {
                                if let Some((modloader, cleo, asi)) =
                                    subsystems.get(&entry.id).copied()
                                {
                                    if modloader
                                    {
                                        let modloader_color = egui::Color32::from_rgb(
                                            MODLOADER_BADGE_RED,
                                            MODLOADER_BADGE_GREEN,
                                            MODLOADER_BADGE_BLUE,
                                        );
                                        ui.colored_label(modloader_color, "M")
                                            .on_hover_text("ModLoader mod");
                                    }
                                    if cleo
                                    {
                                        let cleo_color = egui::Color32::from_rgb(
                                            RUNNING_STATUS_RED,
                                            RUNNING_STATUS_GREEN,
                                            RUNNING_STATUS_BLUE,
                                        );
                                        ui.colored_label(cleo_color, "C")
                                            .on_hover_text("CLEO script");
                                    }
                                    if asi
                                    {
                                        let asi_color = egui::Color32::from_rgb(
                                            ASI_BADGE_RED,
                                            ASI_BADGE_GREEN,
                                            ASI_BADGE_BLUE,
                                        );
                                        ui.colored_label(asi_color, "A")
                                            .on_hover_text("ASI plugin");
                                    }
                                }
                            });
                            // Content flags (MO2-style): conflict arrows first,
                            // then compact category chips (capped). Only present
                            // once the profile's content has been analyzed.
                            table_cell(ui, FLAGS_W, |ui| {
                                let state =
                                    overwrite_map.and_then(|map| map.get(&entry.id));
                                if let Some(state) = state
                                {
                                    let extent = if state.full
                                    {
                                        "all provided files"
                                    }
                                    else if state.partial
                                    {
                                        "some files"
                                    }
                                    else
                                    {
                                        "no conflicts"
                                    };
                                    if state.both
                                    {
                                        ui.colored_label(overwrite_color, "⇅").on_hover_text(
                                            format!(
                                                "Overrides {} file(s) and is overridden in {}; {}",
                                                state.wins, state.losses, extent
                                            ),
                                        );
                                    }
                                    else
                                    {
                                        if state.overwrites_others
                                        {
                                            ui.colored_label(overwrite_color, "⬆")
                                                .on_hover_text(format!(
                                                    "Overrides {} file(s) from lower-priority mods",
                                                    state.wins
                                                ));
                                        }
                                        if state.overwritten
                                        {
                                            ui.colored_label(overwritten_color, "⬇")
                                                .on_hover_text(format!(
                                                    "{} file(s) overwritten by higher-priority mods ({})",
                                                    state.losses, extent
                                                ));
                                        }
                                    }
                                }
                                if let Some(evaluation) =
                                    game_compat_map.and_then(|map| map.get(&entry.id))
                                    && evaluation.status
                                        == GameCompatStatus::ExplicitIncompatible
                                {
                                    ui.colored_label(overwritten_color, "⚠").on_hover_text(
                                        format!(
                                            "Incompatible with the installed game: {}",
                                            evaluation.reason
                                        ),
                                    );
                                }
                                if let Some(badge) =
                                    updates_map.and_then(|map| map.get(&entry.id))
                                {
                                    if badge.own
                                    {
                                        ui.colored_label(overwrite_color, "↻").on_hover_text(
                                            format!(
                                                "Update available{}",
                                                badge
                                                    .latest
                                                    .as_ref()
                                                    .map(|latest| format!(": {latest}"))
                                                    .unwrap_or_default()
                                            ),
                                        );
                                    }
                                    if !badge.dependencies.is_empty()
                                    {
                                        ui.colored_label(overwritten_color, "⇢").on_hover_text(
                                            format!(
                                                "Dependency update available: {}",
                                                badge.dependencies.join(", ")
                                            ),
                                        );
                                    }
                                }
                                if let Some(flags) =
                                    flags_map.as_ref().and_then(|map| map.get(&entry.id))
                                {
                                    if state.is_none() && flags.overwrites_others
                                    {
                                        ui.colored_label(overwrite_color, "⬆").on_hover_text(
                                            "Overwrites files from lower-priority mods",
                                        );
                                    }
                                    if state.is_none() && flags.overwritten
                                    {
                                        ui.colored_label(overwritten_color, "⬇").on_hover_text(
                                            "Some files are overwritten by higher-priority mods",
                                        );
                                    }
                                    for category in flags.categories.iter().take(MAX_CHIPS)
                                    {
                                        ui.small(category.short_label())
                                            .on_hover_text(category.label());
                                    }
                                    let extra = flags.categories.len().saturating_sub(MAX_CHIPS);
                                    if extra > 0
                                    {
                                        ui.small(format!("+{extra}"));
                                    }
                                }
                            });
                            if ui
                                .button("Remove")
                                .on_hover_text("Remove this mod from the profile (asks first)")
                                .clicked()
                            {
                                pending_removal = Some(entry.id.clone());
                            }
                            ui.menu_button("⋯", |ui| {
                                if ui.button("Details…").clicked()
                                {
                                    details = Some(entry.id.clone());
                                    ui.close_menu();
                                }
                                if ui.button("Show files in Content").clicked()
                                {
                                    focus = Some((entry.id.clone(), false));
                                    ui.close_menu();
                                }
                                if ui.button("Show conflicts in Content").clicked()
                                {
                                    focus = Some((entry.id.clone(), true));
                                    ui.close_menu();
                                }
                            })
                            .response
                            .on_hover_text("Open this mod's details, files, or conflicts");
                        })
                        .response;
                    if let Some(target) = move_to
                    {
                        reorder = Some(move_in_list(&order_ids, idx, target));
                    }
                    // Drag feedback + drop resolution over the whole row rect —
                    // only when ordering is allowed (no filter active).
                    if reorderable
                    {
                        let row_zone = ui.interact(
                            row.rect,
                            egui::Id::new(("mod_row", &entry.id)),
                            egui::Sense::hover(),
                        );
                        draw_mod_row_drop_hover(ui, &row, &row_zone);
                        if let Some((from, to)) = mod_row_drop_release(ui, &row, &row_zone, idx)
                        {
                            drag_from = Some(from);
                            drop_to = Some(to);
                        }
                    }
                }
                // Separators positioned at or past the end sit below every mod.
                for sep in separators.iter().filter(|sep| sep.position >= entries_len)
                {
                    let outcome = render_separator_slot(
        ui,
        sep,
        SeparatorSlots {
            collapsed: &collapsed,
            sep_edit: &mut sep_edit,
            entries_len,
        },
    );
                    if let Some(value) = outcome.collapse { sep_collapse = Some(value); }
                        if let Some(value) = outcome.start_edit { sep_start_edit = Some(value); }
                        if let Some(value) = outcome.rename { sep_rename = Some(value); }
                        if let Some(value) = outcome.remove { sep_remove = Some(value); }
                        if let Some(value) = outcome.movement { sep_move = Some(value); }
                }
                if let (Some(from), Some(to)) = (drag_from, drop_to)
                {
                    // A drop onto the source's own slot (or its lower edge) is a no-op.
                    if to != from && to != from + 1
                    {
                        let adjusted = if from < to { to - 1 } else { to };
                        reorder = Some(move_in_list(&order_ids, from, adjusted));
                    }
                }
            });
        let actions = ProfileOrderListActions
        {
            activation,
            reorder,
            pending_removal,
            focus,
            details,
            separator: SeparatorActions {
                edit: sep_edit,
                start_edit: sep_start_edit,
                collapse: sep_collapse,
                rename: sep_rename,
                movement: sep_move,
                remove: sep_remove,
            },
        };
        self.apply_profile_order_list_actions(actions);
    }
}

fn profile_table_header(ui: &mut egui::Ui, name_w: f32)
{
    ui.horizontal(|ui| {
        table_cell(ui, GRIP_W, |_ui| {});
        table_cell(ui, ON_W, |ui| {
            ui.strong("On");
        });
        table_cell(ui, PRIO_W, |ui| {
            ui.strong("#").on_hover_text("Load-order priority");
        });
        table_cell(ui, MOVE_W, |_ui| {});
        table_cell(ui, MOD_THUMBNAIL_W, |_ui| {});
        table_cell(ui, name_w, |ui| {
            ui.strong("Mod");
        });
        table_cell(ui, SUBSYS_W, |ui| {
            ui.strong("Subsys").on_hover_text("ModLoader / CLEO / ASI");
        });
        table_cell(ui, FLAGS_W, |ui| {
            ui.strong("Flags");
        });
        ui.strong("Actions");
    });
}

struct SeparatorOutcome
{
    collapse: Option<String>,
    start_edit: Option<String>,
    rename: Option<(String, String)>,
    remove: Option<String>,
    movement: Option<(String, usize)>,
}

/// The collapse/edit state one separator slot renders against.
struct SeparatorSlots<'a>
{
    collapsed: &'a BTreeSet<String>,
    sep_edit: &'a mut Option<(String, String)>,
    entries_len: usize,
}

fn render_separator_slot(
    ui: &mut egui::Ui,
    sep: &Separator,
    slots: SeparatorSlots<'_>,
) -> SeparatorOutcome
{
    let SeparatorSlots {
        collapsed,
        sep_edit,
        entries_len,
    } = slots;
    let editing = sep_edit.as_ref().is_some_and(|(id, _)| *id == sep.id);
    let mut buf = sep_edit
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    let action = separator_header(
        ui,
        sep,
        SeparatorHeaderState {
            collapsed: collapsed.contains(&sep.id),
            editing,
            buf: &mut buf,
        },
    );
    let edit_state = SeparatorEditState::from_editing(editing);
    update_separator_edit_buffer(edit_state, sep_edit.as_mut(), &buf);
    let mut outcome = SeparatorOutcome {
        collapse: None,
        start_edit: None,
        rename: None,
        remove: None,
        movement: None,
    };
    match action
    {
        Some(SeparatorAction::ToggleCollapse) => outcome.collapse = Some(sep.id.clone()),
        Some(SeparatorAction::StartEdit) => outcome.start_edit = Some(sep.id.clone()),
        Some(SeparatorAction::Commit) => outcome.rename = Some((sep.id.clone(), buf)),
        Some(SeparatorAction::Remove) => outcome.remove = Some(sep.id.clone()),
        Some(SeparatorAction::MoveUp) =>
        {
            outcome.movement = Some((sep.id.clone(), sep.position.saturating_sub(1)));
        }
        Some(SeparatorAction::MoveDown) =>
        {
            outcome.movement = Some((sep.id.clone(), (sep.position + 1).min(entries_len)));
        }
        None =>
        {}
    }

    return outcome;
}
