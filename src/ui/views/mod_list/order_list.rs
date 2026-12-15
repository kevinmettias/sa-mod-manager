//! The ordered mod list itself: one pass that draws every row and separator.
// file-size: allow: profile_mod_order_list is one 496-line function: a single immediate-mode pass whose rows share the snapshot maps, drag state and deferred edits it builds up front, so its body cannot be divided by moving items

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{ProfileModEntry, per_mod_flags, RUNNING_STATUS_RED, RUNNING_STATUS_GREEN, RUNNING_STATUS_BLUE, meta_color, collapsed_hidden_indices, GRIP_W, ON_W, PRIO_W, MOVE_W, SUBSYS_W, FLAGS_W, MOD_ROW_NAME_RESERVED_WIDTH, MOD_ROW_NAME_MIN_WIDTH, profile_table_header, render_separator_slot, SeparatorSlots, apply_separator_outcome, SeparatorOutcomeSinks, move_in_list, table_cell, MOD_ROW_DRAG_SPEED, MOD_THUMBNAIL_W, MOD_THUMBNAIL_IMAGE, MODLOADER_BADGE_RED, MODLOADER_BADGE_GREEN, MODLOADER_BADGE_BLUE, ASI_BADGE_RED, ASI_BADGE_GREEN, ASI_BADGE_BLUE, render_mod_flags_cell, ModFlagMaps, render_mod_row_actions, draw_mod_row_drop_hover, mod_row_drop_release, ProfileOrderListActions, SeparatorActions};

impl SanAndreasModUi
{



    pub(in crate::ui) fn profile_mod_order_list(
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
                        apply_separator_outcome(outcome, SeparatorOutcomeSinks {
                                collapse: &mut sep_collapse,
                                start_edit: &mut sep_start_edit,
                                rename: &mut sep_rename,
                                remove: &mut sep_remove,
                                movement: &mut sep_move,
                            },
                        );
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
                    if let Some(target) = move_to
                    {
                        reorder = Some(move_in_list(&order_ids, idx, target));
                    }
                    // Drag feedback + drop resolution over the whole row rect —
                    // only when ordering is allowed (no filter active).
                    if reorderable
                    {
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
                                        let mut position = idx.saturating_add(1);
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
                                            let target = position.clamp(1, count).saturating_sub(1);
                                            if target != idx
                                            {
                                                move_to = Some(target);
                                            }
                                        }
                                    }
                                    else
                                    {
                                        // Read-only true load-order rank while filtered.
                                        ui.monospace(format!("{:>3}", idx.saturating_add(1))).on_hover_text(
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
                                            move_to = idx.checked_sub(1);
                                        }
                                        if ui
                                            .add_enabled(
                                                idx.saturating_add(1) < count,
                                                egui::Button::new("▼").small(),
                                            )
                                            .on_hover_text("Move down (loads later, overwrites)")
                                            .clicked()
                                        {
                                            move_to = Some(idx.saturating_add(1));
                                        }
                                    }
                                });
                                table_cell(ui, MOD_THUMBNAIL_W, |ui| {
                                    if let Some(texture) = thumbnail_texture
                                    {
                                        let size = egui::vec2(MOD_THUMBNAIL_IMAGE, MOD_THUMBNAIL_IMAGE);
                                        let sized = egui::load::SizedTexture::new(texture, size);
                                        ui.add(egui::Image::new(sized))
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
                                render_mod_flags_cell(
                                    ui,
                                    ModFlagMaps {
                                        entry_id: &entry.id,
                                        overwrite: overwrite_map,
                                        flags: flags_map.as_ref(),
                                        compatibility: game_compat_map,
                                        updates: updates_map,
                                        overwrite_color,
                                        overwritten_color,
                                    },
                                );
                                let actions = render_mod_row_actions(ui, &entry.id);
                                if let Some(id) = actions.remove
                                {
                                    pending_removal = Some(id);
                                }
                                if let Some(id) = actions.details
                                {
                                    details = Some(id);
                                }
                                if let Some(target) = actions.focus
                                {
                                    focus = Some(target);
                                }
                            })
                            .response;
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
                    apply_separator_outcome(outcome, SeparatorOutcomeSinks {
                            collapse: &mut sep_collapse,
                            start_edit: &mut sep_start_edit,
                            rename: &mut sep_rename,
                            remove: &mut sep_remove,
                            movement: &mut sep_move,
                        },
                    );
                }
                if let (Some(from), Some(to)) = (drag_from, drop_to)
                {
                    // A drop onto the source's own slot (or its lower edge) is a no-op.
                    if to != from && to != from.saturating_add(1)
                    {
                        let adjusted = if from < to { to.saturating_sub(1) } else { to };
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
