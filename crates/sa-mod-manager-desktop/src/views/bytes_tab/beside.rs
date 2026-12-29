//! What stands beside the bytes: their values, the named places of a save, what was found, machine code,
//! the differences to another file, and checksums.

use eframe::egui::{self, Label, RichText, Sense};
use super::super::super::window::{BytesPanelState, BytesSide, place_of};
use super::super::cards::card;
use super::super::chips::choice;
use super::super::hint::{Explained, Said};
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{counted, fact_line, nothing_here, text_field, thousands, told};
use super::super::search_field::search_field;
use crate::byte_editing::inspector::readings;
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::{Endian, hex};
use crate::machine_code::Width;
use crate::machine_code::image::Image;
use crate::machine_code::reading::{LONGEST, instructions, pattern_of};
use crate::prelude::AppError;
use crate::theme::{self, colors};

pub(super) const LINE_HEIGHT: f32 = 22.0;
const NAME_WIDTH: f32 = 110.0;
const SHOWN_CODE: usize = 24;
/// The list of uses leaves room for the code below it.
const USES_HEIGHT: f32 = 170.0;
/// Enough for the header of a program with its table of sections.
const HEADER_BYTES: usize = 4096;

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let (has_fields, has_compared) = panel.open.as_ref().map_or((false, false), |open| return (!open.fields.is_empty(), open.compared.is_some()));
    ui.horizontal_wrapped(|ui| {
        choice(ui, &mut panel.side, BytesSide::Values, "Values", None).explained(&hints::VALUES);
        if has_fields
        {
            choice(ui, &mut panel.side, BytesSide::Fields, "Named places", None).explained(&hints::NAMED_PLACES);
        }
        choice(ui, &mut panel.side, BytesSide::Change, "Change", None).explained(&hints::CHANGE);
        choice(ui, &mut panel.side, BytesSide::Found, "Found", Some(panel.found.len()).filter(|count| return *count > 0)).explained(&hints::FOUND);
        choice(ui, &mut panel.side, BytesSide::Code, "Code", None).explained(&hints::CODE);
        if has_compared
        {
            choice(ui, &mut panel.side, BytesSide::Compared, "Differences", None).explained(&hints::DIFFERENCES);
        }
        choice(ui, &mut panel.side, BytesSide::Template, "Template", None).explained(&hints::TEMPLATE);
        choice(ui, &mut panel.side, BytesSide::Script, "Script", None).explained(&hints::SCRIPT);
        let noted = panel.open.as_ref().map(|open| return open.notes.len()).filter(|count| return *count > 0);
        choice(ui, &mut panel.side, BytesSide::Notes, "Notes", noted).explained(&hints::NOTES);
        choice(ui, &mut panel.side, BytesSide::Texts, "Texts", None).explained(&hints::TEXTS);
        let inside = panel.inner.found.as_ref().map(Vec::len).filter(|count| return *count > 0);
        choice(ui, &mut panel.side, BytesSide::Inside, "Files in it", inside).explained(&hints::INSIDE);
        choice(ui, &mut panel.side, BytesSide::Overview, "Overview", None).explained(&hints::OVERVIEW);
        choice(ui, &mut panel.side, BytesSide::Picture, "Picture", None).explained(&hints::PICTURE);
        choice(ui, &mut panel.side, BytesSide::Checksums, "Checksums", None).explained(&hints::CHECKSUMS);
    });
    ui.add_space(4.0);
    return card(ui, |ui| {
        ui.set_min_height(ui.available_height());
        return match panel.side
        {
            BytesSide::Values => values(ui, panel),
            BytesSide::Fields => {
                fields(ui, panel);
                Ok(())
            }
            BytesSide::Found => found(ui, panel),
            BytesSide::Change => super::change_side::show(ui, panel),
            BytesSide::Code => code(ui, panel),
            BytesSide::Compared => {
                compared(ui, panel);
                Ok(())
            }
            BytesSide::Checksums => checksums(ui, panel),
            BytesSide::Template => super::template_tree::show(ui, panel),
            BytesSide::Script => super::script_side::show(ui, panel),
            BytesSide::Notes => super::notes::notes(ui, panel),
            BytesSide::Texts => super::notes::texts(ui, panel),
            BytesSide::Inside => super::inside_side::show(ui, panel),
            BytesSide::Overview => super::overview::show(ui, panel),
            BytesSide::Picture => {
                super::picture_side::show(ui, panel);
                Ok(())
            }
        };
    });
}

/// A line that leads to a place when it is clicked.
pub(super) fn leading_line<'a>(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>, said: impl Into<Said<'a>>) -> bool
{
    let line = ui.add(Label::new(text).truncate().sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
    return line.explained(said).clicked();
}

pub(super) fn mono(text: String) -> RichText
{
    return RichText::new(text).monospace().size(theme::SMALL_SIZE);
}

/// The bytes at the cursor as every kind of number and text. Each can be typed over.
fn values(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let marked = panel.marked();
    let at = marked.start;
    let length = marked.end.saturating_sub(at);
    ui.horizontal(|ui| {
        ui.label(theme::strong(ui, format!("{at:X}"), theme::BODY_SIZE)).explained(&hints::WHERE_YOU_ARE);
        ui.label(theme::muted(ui, if length > 1 { format!("{length} bytes marked") } else { format!("byte {at}") })).explained(&hints::WHERE_YOU_ARE);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.checkbox(&mut panel.is_big_endian, "Highest byte first").explained(&hints::HIGHEST_FIRST);
        });
    });
    if let Some(field) = panel.field_at(at)
    {
        let shown = format!("{} = {}", field.path, field.shown());
        ui.label(theme::strong(ui, shown, theme::SMALL_SIZE));
        if !field.description.is_empty()
        {
            told(ui, &field.description);
        }
    }
    ui.separator();
    let endian = if panel.is_big_endian { Endian::Big } else { Endian::Little };
    let rows = panel.open.as_ref().map(|open| return readings(&open.file.document, at, endian)).unwrap_or_default();
    let mut written = None;
    egui::ScrollArea::vertical().id_salt("bytes_values").auto_shrink([false, false]).show(ui, |ui| {
        for row in rows
        {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(NAME_WIDTH, LINE_HEIGHT), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_width(NAME_WIDTH);
                    ui.add(Label::new(theme::muted(ui, row.name)).truncate()).explained(hints::READ_AS.named(row.name).about(meaning_of(row.name)));
                });
                let Some(kind) = row.kind else
                {
                    ui.add(Label::new(mono(row.text)).truncate()).explained(hints::READ_AS.named(row.name).about(meaning_of(row.name)));
                    return;
                };
                if let Some(text) = typed_over(ui, row.name, at, &row.text)
                {
                    written = Some((kind, text));
                }
            });
        }
    });
    if let Some((kind, text)) = written
    {
        let bytes = kind.encode(&text).map_err(AppError::Usage)?;
        // A value has the place of the one that was there, also while bytes are put in between.
        let is_inserting = std::mem::replace(&mut panel.is_inserting, false);
        let done = panel.put(&bytes);
        panel.is_inserting = is_inserting;
        panel.go_to(at, 1);
        return done;
    }
    return Ok(());
}

/// What a short name stands for: `u` is never below 0, `i` can be, `f` has a fraction, and the number
/// says how many bits there are.
fn meaning_of(name: &str) -> String
{
    let whole = match name
    {
        "binary" => "The eight bits of the first byte.",
        "unix time" | "unix time 64" => "The seconds since 1970, as a date.",
        "windows time" => "The time as Windows counts it, in tiny steps since 1601.",
        "dos time" => "Date and time in four bytes, as archives and old programs keep them.",
        "bool" => "Yes when the first byte is 1, and no when it is 0.",
        "text" | "utf8" | "utf16" | "utf16be" => "The bytes as letters, as far as they are any.",
        "uleb128" => "A whole number that takes only as many bytes as it needs.",
        "guid" => "Sixteen bytes as an id that Windows programs use.",
        "color" => "Four bytes as red, green, blue and how solid the colour is.",
        _ => "",
    };
    if !whole.is_empty()
    {
        return whole.to_string();
    }
    let bytes = name.get(1..).and_then(|bits| return bits.parse::<u32>().ok()).and_then(|bits| return bits.checked_div(8));
    let kind = match name.get(..1)
    {
        Some("u") => "A whole number that is never below 0",
        Some("i") => "A whole number that can be below 0",
        Some("f") => "A real number, one with a fraction",
        _ => return String::new(),
    };
    return bytes.map(|bytes| return format!("{kind}, of {bytes} {}.", if bytes == 1 { "byte" } else { "bytes" })).unwrap_or_default();
}

/// A field with a value that is there. Returns what was typed instead, once Enter is pressed.
fn typed_over(ui: &mut egui::Ui, name: &str, at: u64, text: &str) -> Option<String>
{
    let id = ui.id().with((name, at));
    let mut typed = ui.data(|data| return data.get_temp::<String>(id)).unwrap_or_else(|| return text.to_string());
    let field = ui.add(text_field(&mut typed).id(id.with("field")).font(egui::FontId::monospace(theme::SMALL_SIZE)).desired_width(f32::INFINITY)).explained(hints::VALUE_HERE.named(name));
    if field.has_focus()
    {
        ui.data_mut(|data| data.insert_temp(id, typed));
        return None;
    }
    if !field.lost_focus()
    {
        return None;
    }
    ui.data_mut(|data| data.remove::<String>(id));
    let is_meant = ui.input(|input| return input.key_pressed(egui::Key::Enter));
    return Some(typed).filter(|typed| return is_meant && typed != text);
}

fn fields(ui: &mut egui::Ui, panel: &mut BytesPanelState)
{
    search_field(ui, &mut panel.field_search, ui.available_width() - 8.0, &hints::SEARCH_NAMED);
    let sought = panel.field_search.to_lowercase();
    let mut goes_to = None;
    if let Some(open) = &panel.open
    {
        let rows: Vec<_> = open.fields.iter().filter(|field| {
            return sought.is_empty() || field.path.to_lowercase().contains(&sought) || field.description.to_lowercase().contains(&sought);
        }).collect();
        let area = egui::ScrollArea::vertical().id_salt("bytes_fields").auto_shrink([false, false]);
        area.show_rows(ui, LINE_HEIGHT, rows.len(), |ui, shown| {
            for field in rows.get(shown).unwrap_or_default()
            {
                let line = format!("{:06X}  {} = {}", field.offset, field.path, field.shown());
                if leading_line(ui, mono(line), hints::A_NAMED_PLACE.named(&field.path).about(&field.description))
                {
                    goes_to = Some(place_of(field));
                }
            }
        });
    }
    if let Some(place) = goes_to
    {
        panel.go_to(place.start, place.end.saturating_sub(place.start));
    }
}

fn found(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    if panel.many.is_busy() || panel.many.found.is_some()
    {
        panel.wants_open = super::many_list::show(ui, panel)?;
        return Ok(());
    }
    let mut done = panel.follow_letters();
    if panel.letters.is_some()
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(theme::muted(ui, "Looking for the text in other letters"));
        });
        return done;
    }
    if panel.found.is_empty()
    {
        nothing_here(ui, "Nothing was found", "Type what to find over the bytes. F3 goes to the next place");
        // Where the usual letters find nothing, the game may have its own.
        let is_text = panel.search_kind == "text" && !panel.search.trim().is_empty();
        if is_text && ui.vertical_centered(|ui| return labeled_button(ui, Icon::Text, "Look for it in other letters", Weight::Plain).explained(&hints::OTHER_LETTERS).clicked()).inner
        {
            done = done.and(panel.find_letters(ui.ctx()));
        }
        return done;
    }
    ui.label(theme::muted(ui, format!("{} places", thousands(panel.found.len()))));
    let mut goes_to = None;
    if let Some(open) = &panel.open
    {
        let area = egui::ScrollArea::vertical().id_salt("bytes_found").auto_shrink([false, false]);
        area.show_rows(ui, LINE_HEIGHT, panel.found.len(), |ui, shown| {
            for found in panel.found.get(shown).unwrap_or_default()
            {
                let bytes = open.file.document.bytes_up_to(found.at, 12);
                if leading_line(ui, mono(format!("{:08X}  {}", found.at, hex(&bytes))), &hints::A_FOUND_PLACE)
                {
                    goes_to = Some(*found);
                }
            }
        });
    }
    if let Some(found) = goes_to
    {
        panel.go_to(found.at, u64::try_from(found.length).unwrap_or(1));
    }
    return done;
}

/// The machine code from the cursor on, with the addresses it has in the running program.
fn code(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = panel.follow_uses();
    let names = panel.code_names();
    let at = panel.marked().start;
    let mut goes_to = None;
    if let Some(names) = &names
    {
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!panel.code.is_busy(), |ui| {
                if labeled_button(ui, Icon::Search, "Which code uses this place", Weight::Plain).explained(&hints::WHICH_CODE).clicked()
                {
                    done = panel.find_uses(ui.ctx());
                }
            });
            if panel.code.is_busy()
            {
                ui.spinner();
            }
        });
        if let Some(found) = &panel.code.uses
        {
            ui.label(theme::strong(ui, format!("{} of {:X}", counted(found.uses.len(), "use", "uses"), found.address), theme::SMALL_SIZE));
            egui::ScrollArea::vertical().id_salt("bytes_uses").max_height(USES_HEIGHT).auto_shrink([false, true]).show_rows(ui, LINE_HEIGHT, found.uses.len(), |ui, shown| {
                for used in found.uses.get(shown).unwrap_or_default()
                {
                    if leading_line(ui, mono(format!("{:08X}  {}", used.at, used.text)), &hints::A_CODE_USE)
                    {
                        goes_to = names.image().place_of(used.at);
                    }
                }
            });
            ui.separator();
        }
    }
    if let Some(open) = &panel.open
    {
        let document = &open.file.document;
        let image = Image::of(&document.bytes_up_to(0, HEADER_BYTES));
        let address = image.as_ref().and_then(|image| return image.address_of(at));
        let width = image.as_ref().map_or(Width::Bits32, |image| return image.width);
        let rows = instructions(&document.bytes_up_to(at, SHOWN_CODE.saturating_mul(LONGEST)), address.unwrap_or(at), width, SHOWN_CODE);
        let section = image.as_ref().and_then(|image| return image.section_at(address?)).map(|section| return section.name.clone());
        let words = match (&image, address)
        {
            (Some(_), Some(address)) => format!("{address:X} in the running program, {}", section.unwrap_or_default()),
            (Some(image), None) => format!("This place is not run. The program begins at {:X}", image.place_of(image.entry).unwrap_or(0)),
            (None, _) => "Read as machine code of 32 bits".to_string(),
        };
        ui.label(theme::muted(ui, words));
        ui.separator();
        egui::ScrollArea::vertical().id_salt("bytes_code").auto_shrink([false, false]).show(ui, |ui| {
            for row in &rows
            {
                let target = row.target.and_then(|target| return image.as_ref().map_or(Some(target), |image| return image.place_of(target)));
                let meaning = names.as_ref().and_then(|names| return names.meaning(row, &names.read_file(document)));
                let meaning = meaning.map(|words| return format!("   ; {words}")).unwrap_or_default();
                let line = mono(format!("{:08X}  {}{meaning}", row.at, row.text));
                let line = if target.is_some() { line.color(colors(ui).accent) } else { line };
                if leading_line(ui, line, hints::AN_INSTRUCTION.now(format!("Its bytes are {}.", hex(&row.bytes))))
                {
                    let own = row.at.checked_sub(address.unwrap_or(at)).and_then(|on| return at.checked_add(on));
                    goes_to = target.or(own);
                }
            }
            ui.add_space(8.0);
            if labeled_button(ui, Icon::Copy, "Copy a pattern", Weight::Plain)
                .explained(&hints::COPY_PATTERN)
                .clicked()
            {
                ui.ctx().copy_text(pattern_of(rows.get(..rows.len().min(6)).unwrap_or_default()));
            }
        });
    }
    if let Some(at) = goes_to
    {
        panel.go_to(at, 1);
    }
    return done;
}

fn compared(ui: &mut egui::Ui, panel: &mut BytesPanelState)
{
    let mut goes_to = None;
    if let Some(compared) = panel.open.as_ref().and_then(|open| return open.compared.as_ref())
    {
        let count = compared.differences.len();
        let more = if compared.is_cut { " and more" } else { "" };
        ui.label(theme::strong(ui, compared.path.file_name().unwrap_or_default().to_string_lossy(), theme::SMALL_SIZE)).explained(hints::OTHER_FILE.now(compared.path.display().to_string()));
        ui.label(theme::muted(ui, if count == 0 { "The files are the same".to_string() } else { format!("{}{more} places differ", thousands(count)) }));
        let area = egui::ScrollArea::vertical().id_salt("bytes_compared").auto_shrink([false, false]);
        area.show_rows(ui, LINE_HEIGHT, count, |ui, shown| {
            for difference in compared.differences.get(shown).unwrap_or_default()
            {
                let length = difference.first.end.saturating_sub(difference.first.start);
                let field = panel.field_at(difference.first.start).map(|field| return format!("  {}", field.path)).unwrap_or_default();
                if leading_line(ui, mono(format!("{:08X}  {length} bytes{field}", difference.first.start)), &hints::A_DIFFERENCE)
                {
                    goes_to = Some((difference.first.start, length));
                }
            }
        });
    }
    if let Some((at, length)) = goes_to
    {
        panel.go_to(at, length);
    }
}

fn checksums(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    told(ui, "Of what is marked, or of the whole file while nothing is");
    let done = if labeled_button(ui, Icon::Reload, "Compute", Weight::Plain).explained(&hints::COMPUTE).clicked() { panel.sum_up() } else { Ok(()) };
    if let Some(open) = &panel.open
    {
        egui::ScrollArea::vertical().id_salt("bytes_checksums").auto_shrink([false, false]).show(ui, |ui| {
            for (kind, text) in &open.checksums
            {
                fact_line(ui, hints::A_CHECKSUM.named(kind.id()), text);
            }
        });
    }
    return done;
}
