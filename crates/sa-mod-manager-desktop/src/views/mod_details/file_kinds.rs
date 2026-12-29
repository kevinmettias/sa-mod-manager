//! What the files of a mod are: a chip for each kind, with how many there are.

use eframe::egui::{self, Align, Layout, vec2};
use super::super::super::window::{FileChoice, ManagerWindow, ModDetailsTab};
use super::super::cards::{card, heading};
use super::super::chips::Chip;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_parts::{thousands, told};
use super::human_bytes;
use crate::prelude::ModFile;
use crate::theme;

/// One kind of the files of a mod.
#[derive(Debug, PartialEq)]
pub(super) struct FileKind
{
    choice: FileChoice,
    name: String,
    files: usize,
    bytes: u64,
}

/// The kinds there are, the one with most files first. What says little about the
/// mod comes last: files of no known kind, then those that are not copied.
pub(super) fn kinds_of(files: &[ModFile]) -> Vec<FileKind>
{
    let mut kinds: Vec<FileKind> = Vec::new();
    for file in files
    {
        let choice = file.kind.clone().map_or(FileChoice::NotCopied, FileChoice::Of);
        match kinds.iter_mut().find(|known| return known.choice == choice)
        {
            Some(known) =>
            {
                known.files = known.files.saturating_add(1);
                known.bytes = known.bytes.saturating_add(file.bytes);
            }
            None =>
            {
                let name = file.kind.as_ref().map_or_else(|| return "Not copied".to_string(), |kind| return kind.label());
                kinds.push(FileKind { choice, name, files: 1, bytes: file.bytes });
            }
        }
    }
    let telling_last = |kind: &FileKind| match &kind.choice
    {
        FileChoice::NotCopied => 2,
        FileChoice::Of(category) if category.is_remainder() => 1,
        FileChoice::Of(_) | FileChoice::All => 0,
    };
    kinds.sort_by(|one, other| {
        return telling_last(one).cmp(&telling_last(other)).then(other.files.cmp(&one.files)).then_with(|| return one.name.cmp(&other.name));
    });
    return kinds;
}

pub(super) fn counted(files: usize) -> String
{
    return if files == 1 { "1 file".to_string() } else { format!("{} files", thousands(files)) };
}

/// How many files these are, and how much room they take.
pub(super) fn measured<'a>(files: impl Iterator<Item = &'a ModFile>) -> String
{
    let (count, bytes) = files.fold((0_usize, 0_u64), |(count, bytes), file| {
        return (count.saturating_add(1), bytes.saturating_add(file.bytes));
    });
    return if count == 0 { counted(0) } else { format!("{}, {}", counted(count), human_bytes(bytes)) };
}

/// A chip for each kind, and the choice of the one that was clicked.
pub(super) fn kind_chips(ui: &mut egui::Ui, kinds: &[FileKind], chosen: &FileChoice) -> Option<FileChoice>
{
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for kind in kinds
        {
            let about = format!("{}, {}", counted(kind.files), human_bytes(kind.bytes));
            let hint = match kind.choice
            {
                FileChoice::NotCopied => &hints::mods::NOT_COPIED,
                FileChoice::Of(_) | FileChoice::All => &hints::mods::KIND_OF_FILES,
            };
            let chip = Chip::new(&kind.name, kind.choice == *chosen).count(thousands(kind.files));
            if chip.show(ui).explained(hint.named(&kind.name).now(about)).clicked()
            {
                clicked = Some(kind.choice.clone());
            }
        }
    });
    return clicked;
}

impl ManagerWindow
{
    /// What the mod brings, by kind. A click on a kind lists its files.
    pub(super) fn brought_card(&mut self, ui: &mut egui::Ui)
    {
        let Some(details) = self.mod_info.as_mut().filter(|details| return !details.files.is_empty()) else
        {
            return;
        };
        let kinds = kinds_of(&details.files);
        let clicked = card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.horizontal(|ui| {
                heading(ui, Icon::Content, &hints::mods::BROUGHT);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(theme::muted(ui, measured(details.files.iter()))).explained(&hints::mods::HOW_LARGE);
                });
            });
            if details.files.iter().all(|file| return file.kind.is_none())
            {
                told(ui, "Nothing of it is copied into the game: nothing says where its files go. That can be set under \u{201c}Where it goes\u{201d}.");
            }
            // None is chosen here: a chip leads to the list.
            return kind_chips(ui, &kinds, &FileChoice::All);
        });
        if let Some(choice) = clicked
        {
            details.file_choice = choice;
            details.tab = ModDetailsTab::Files;
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::model::ContentCategory;
    use crate::prelude::FixtureValue;

    fn file(path: &str, kind: Option<&str>, bytes: u64) -> ModFile
    {
        let kind = kind.map(|id| return ContentCategory::from_str(id).fixture("a shipped category"));
        return ModFile { path: path.to_string(), bytes, kind, target: None };
    }

    #[test]
    fn what_tells_about_a_mod_comes_before_what_says_little()
    {
        let files = [
            file("readme.txt", None, 1), file("notes.txt", None, 1), file("more.txt", None, 1),
            file("strange.zzz", Some("other"), 5), file("odd.zzz", Some("other"), 5),
            file("a.ogg", Some("audio"), 100), file("car.txd", Some("textures"), 10), file("bus.txd", Some("textures"), 20),
        ];
        let told: Vec<(String, usize, u64)> = kinds_of(&files).into_iter().map(|kind| return (kind.name, kind.files, kind.bytes)).collect();
        let label = |id: &str| return ContentCategory::from_str(id).fixture("a shipped category").label();
        let expected = [(label("textures"), 2, 30), (label("audio"), 1, 100), (label("other"), 2, 10), ("Not copied".to_string(), 3, 3)];
        assert_eq!(told, expected);
    }

    #[test]
    fn a_click_on_a_kind_asks_for_its_files()
    {
        let kinds = kinds_of(&[file("car.txd", Some("textures"), 10), file("readme.txt", None, 1)]);
        let context = egui::Context::default();
        let on_first = egui::pos2(24.0, 22.0);
        let mut asked = Vec::new();
        for pressed in [None, Some(true), Some(false)]
        {
            let button = pressed.map(|pressed| {
                return egui::Event::PointerButton { pos: on_first, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            });
            let events = [egui::Event::PointerMoved(on_first)].into_iter().chain(button).collect();
            let _ = context.run(egui::RawInput { events, ..Default::default() }, |context| {
                egui::CentralPanel::default().show(context, |ui| asked.extend(kind_chips(ui, &kinds, &FileChoice::All)));
            });
        }
        assert_eq!(asked, [FileChoice::Of(ContentCategory::from_str("textures").fixture("a shipped category"))]);
    }

    #[test]
    fn files_are_measured_together()
    {
        let files = [file("a.ogg", Some("audio"), 1024), file("b.ogg", Some("audio"), 1024)];
        assert_eq!(measured(files.iter()), format!("2 files, {}", human_bytes(2048)));
        assert_eq!(measured(files.iter().take(0)), "0 files");
        assert_eq!(counted(1), "1 file");
        assert_eq!(counted(1200), "1,200 files");
    }
}
