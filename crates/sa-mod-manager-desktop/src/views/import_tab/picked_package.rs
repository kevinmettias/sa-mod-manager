//! The package that is looked at: what it is, what to do with it, and what it would
//! put where.

use eframe::egui::{self, Align, Layout, Rect, Sense, Vec2, vec2};
use super::{Around, ImportAsk, size_in_words};
use super::brought_packages::{shared_in_words, waiting_in_words};
use super::readme_advice::readme_advice;
use super::super::cards::{card, overline};
use super::super::chips::{Chip, choice, toggle};
use super::super::compact_text::as_sentence;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::mod_texts::mod_texts;
use super::super::mod_tile::paint_mod_tile;
use super::super::page_parts::{LongList, counted, fact_line, notice, notice_with, told, told_line, text_field};
use super::super::scroll_fade::show_faded;
use super::super::tree_list::{TreeAsk, TreeLook, tree_list};
use crate::model::ManualPayload;
use crate::prelude::{PackageOption, human_bytes};
use crate::theme::{self, colors};
use crate::window::{ImportTray, KnownPackage, PackageSide, TrayPackage, TrayStep};

const TILE_SIDE: f32 = 56.0;

/// The height of the files where the page itself scrolls.
const TREE_HEIGHT: f32 = 420.0;

/// How many parts, warnings, mods and files are shown before somebody asks for all.
const FIRST_OPTIONS: usize = 12;
const FIRST_WARNINGS: usize = 3;
const FIRST_LEFT_OUT: usize = 60;

/// So many kinds of files are named.
const MOST_KINDS: usize = 5;

/// So many mods are named that share files with the package.
const MOST_SHARING: usize = 8;

/// The longest text about a mod that stands here; its texts have the rest.
const LONGEST_TEXT: usize = 320;

const PASSWORD_WIDTH: f32 = 200.0;
const CONTROL_GAP: f32 = 6.0;

/// Draw the picked package, when there is one. `fills` is whether it has a side of
/// the page for itself, down to the lower edge.
pub(super) fn picked_package(ui: &mut egui::Ui, tray: &mut ImportTray, around: &Around, fills: bool, asks: &mut Vec<ImportAsk>)
{
    let Some(path) = tray.picked.clone() else
    {
        return;
    };
    let Some(package) = tray.package_mut(&path) else
    {
        return;
    };
    // Its own memory: which texts are open, and how far the files are scrolled.
    ui.push_id(&path, |ui| {
        ui.spacing_mut().item_spacing.y = super::CARD_GAP;
        card(ui, |ui| about_package(ui, package, around, asks));
        if package.known.is_some()
        {
            sides_of_package(ui, package, around, fills, asks);
        }
    });
}

/// The name, the state and the commands of a package, and what to know before it is
/// imported.
fn about_package(ui: &mut egui::Ui, package: &mut TrayPackage, around: &Around, asks: &mut Vec<ImportAsk>)
{
    ui.spacing_mut().item_spacing.y = 10.0;
    package_head(ui, package);
    if let Some(known) = &package.known
    {
        let display = &known.outline.display;
        let text = display.summary.as_ref().or(display.description.as_ref()).map(|text| return text.trim()).filter(|text| return !text.is_empty());
        if let Some(text) = text
        {
            told_line(ui, &super::super::clip_text(text, LONGEST_TEXT)).explained(&hints::import::ABOUT_MOD);
        }
    }
    commands_for(ui, package, around, asks);
    if matches!(package.step, TrayStep::Done(_))
    {
        return;
    }
    if let Some(known) = &package.known
    {
        what_to_know(ui, known, around);
    }
    options_of(ui, package);
}

fn package_head(ui: &mut egui::Ui, package: &TrayPackage)
{
    let title = package.title();
    let id = package.known.as_ref().map_or_else(|| return title.to_lowercase(), |known| return known.outline.mod_id.clone());
    let file = package.path.file_name().unwrap_or_default().to_string_lossy().to_string();
    ui.horizontal_top(|ui| {
        let (tile, picture) = ui.allocate_exact_size(Vec2::splat(TILE_SIDE), Sense::hover());
        paint_mod_tile(ui, tile, [&id, &title], None, 1.0);
        picture.explained(&hints::import::PACKAGE_NAME);
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(theme::strong(ui, title.as_str(), theme::TITLE_SIZE)).truncate()).explained(&hints::import::PACKAGE_NAME);
            let known = package.known.as_ref();
            let display = known.map(|known| return &known.outline.display);
            let author = display.and_then(|display| return display.author.as_ref()).map(|author| return format!("by {author}"));
            let version = display.and_then(|display| return display.version.as_ref()).map(|version| return format!("version {}", version.trim_start_matches(['v', 'V'])));
            let size = known.map(|known| return size_in_words(known.outline.files.len(), known.bytes()));
            let facts: Vec<String> = [author, version, size].into_iter().flatten().collect();
            if !facts.is_empty()
            {
                ui.add(egui::Label::new(theme::muted(ui, facts.join("  \u{b7}  "))).truncate()).explained(&hints::import::PACKAGE_FACTS);
            }
            // A name that was made of the file's has nothing more to tell.
            let line = egui::RichText::new(file.as_str()).size(theme::SMALL_SIZE).color(colors(ui).faint);
            ui.add(egui::Label::new(line).truncate()).explained(hints::import::PACKAGE_FILE.now(package.path.display().to_string()));
        });
    });
}

/// What can be done with a package as far as it has come.
fn commands_for(ui: &mut egui::Ui, package: &mut TrayPackage, around: &Around, asks: &mut Vec<ImportAsk>)
{
    let path = package.path.clone();
    match package.step.clone()
    {
        TrayStep::Waiting | TrayStep::Reading => working(ui, "Reading what it brings\u{2026}", &hints::import::READING_PACKAGE),
        TrayStep::Importing { .. } => working(ui, "Putting it into the library\u{2026}", &hints::import::PUTTING_IN),
        TrayStep::Asked { .. } =>
        {
            ui.horizontal(|ui| {
                Icon::Clock.show(ui, 16.0, colors(ui).muted).explained(&hints::import::WAITS);
                ui.label(waiting_in_words(around)).explained(&hints::import::WAITS);
                if labeled_button(ui, Icon::Close, "Not yet", Weight::Plain).explained(&hints::import::NOT_YET).clicked()
                {
                    asks.push(ImportAsk::NotYet(path));
                }
            });
        }
        TrayStep::Ready =>
        {
            if !package.is_settled()
            {
                let words = "Choose which part of it you want. Nothing of it gets into the game until then.";
                notice(ui, Icon::Sliders, colors(ui).accent, words).explained(&hints::import::NEEDS_CHOICE);
                return;
            }
            let is_known = package.known.as_ref().is_some_and(|known| return known.outline.is_known);
            ui.horizontal_wrapped(|ui| {
                let replaced = if is_known { ". It replaces the version you have, which is kept" } else { "" };
                let said = hints::import::IMPORT_ON.now(format!("It will be on in {}{replaced}", around.profile));
                if labeled_button(ui, Icon::Import, "Import and switch on", Weight::Main).explained(said).clicked()
                {
                    asks.push(ImportAsk::Import { path: path.clone(), switch_on: true });
                }
                let hint = if is_known { &hints::import::REPLACE } else { &hints::import::ONLY_LIBRARY };
                if labeled_button(ui, Icon::Library, hint.name, Weight::Plain).explained(hint).clicked()
                {
                    asks.push(ImportAsk::Import { path, switch_on: false });
                }
            });
        }
        TrayStep::Refused(reason) => refusal(ui, package, &reason),
        TrayStep::Done(id) => done(ui, package, &id, around, asks),
    }
}

fn working(ui: &mut egui::Ui, text: &str, hint: &Hint)
{
    ui.horizontal(|ui| {
        ui.spinner().explained(hint);
        ui.label(theme::muted(ui, text)).explained(hint);
    });
}

/// Why it cannot be imported, and another try: with a password, where it may be that.
fn refusal(ui: &mut egui::Ui, package: &mut TrayPackage, reason: &str)
{
    let mut again = false;
    let danger = colors(ui).danger;
    notice_with(ui, Icon::Warning, danger, |ui| {
        ui.label(theme::strong(ui, "This cannot be imported", theme::BODY_SIZE)).explained(&hints::import::REFUSED);
        ui.add(egui::Label::new(as_sentence(reason)).wrap()).explained(&hints::import::REFUSED);
        ui.horizontal(|ui| {
            if !package.path.is_dir()
            {
                let field = text_field(&mut package.wish.password).password(true).hint_text("Password, if it has one").desired_width(PASSWORD_WIDTH);
                let field = ui.add(field).explained(&hints::import::PASSWORD);
                again = field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
            }
            again |= labeled_button(ui, Icon::Reload, "Read it again", Weight::Plain).explained(&hints::import::READ_PACKAGE_AGAIN).clicked();
        });
    });
    if again
    {
        package.read_again(package.wish.clone());
    }
}

/// It is in the library: what comes next.
fn done(ui: &mut egui::Ui, package: &TrayPackage, id: &str, around: &Around, asks: &mut Vec<ImportAsk>)
{
    let colors = colors(ui);
    let is_on = around.is_on(id) == Some(true);
    let text = if is_on { format!("It is in the library, and on in {}.", around.profile) } else { "It is in the library. No profile was changed.".to_string() };
    notice(ui, Icon::Check, colors.done, &text).explained(&hints::import::IN_LIBRARY);
    let outline = package.known.as_ref().map(|known| return &known.outline);
    if outline.is_some_and(|outline| return outline.needs_review)
    {
        notice_with(ui, Icon::Warning, colors.warning, |ui| {
            let words = egui::Label::new("Have a look at its files: the game does not start with a package like this one until you agree.");
            ui.add(words.wrap()).explained(&hints::import::WAITS_FOR_YOU);
            if labeled_button(ui, Icon::Check, "Let it run", Weight::Plain).explained(&hints::import::LET_IT_RUN).clicked()
            {
                asks.push(ImportAsk::Approve(id.to_string()));
            }
        });
    }
    if let Some(steps) = outline.map(|outline| return outline.steps.len()).filter(|steps| return *steps > 0)
    {
        let text = format!("{} left for you to do by hand; they are listed below.", counted(steps, "step is", "steps are"));
        notice(ui, Icon::Dumbbell, colors.warning, &text).explained(&hints::import::STEPS_LEFT);
    }
    ui.horizontal_wrapped(|ui| {
        let now = format!("It will be on in {}", around.profile);
        if !is_on && labeled_button(ui, Icon::Plus, "Switch it on", Weight::Main).explained(hints::import::SWITCH_ON.now(now)).clicked()
        {
            asks.push(ImportAsk::SwitchOn(id.to_string()));
        }
        if labeled_button(ui, Icon::Text, "Details", Weight::Plain).explained(&hints::import::DETAILS).clicked()
        {
            asks.push(ImportAsk::Details(id.to_string()));
        }
        if labeled_button(ui, Icon::Close, "Take it off this page", Weight::Plain).explained(&hints::import::PUT_AWAY).clicked()
        {
            asks.push(ImportAsk::PutAway(package.path.clone()));
        }
    });
}

/// What is worth to know before it is imported.
fn what_to_know(ui: &mut egui::Ui, known: &KnownPackage, around: &Around)
{
    let colors = colors(ui);
    if known.outline.needs_review
    {
        let words = "Have a look at its files: a package like this one waits for your word after the import, before the game starts with it.";
        notice(ui, Icon::Warning, colors.warning, words).explained(&hints::import::WAITS_FOR_YOU);
    }
    if let Some(shared) = shared_in_words(known, around)
    {
        let lost = known.comparison.as_ref().map_or(0, |comparison| {
            let is_lost = |entry: &&crate::prelude::ContentEntry| return entry.is_conflict() && entry.winner() != known.outline.mod_id;
            return comparison.entries.iter().filter(is_lost).count();
        });
        let end = match lost
        {
            0 => "This one would win them.".to_string(),
            lost => format!("This one would lose {}.", counted(lost, "of them", "of them")),
        };
        let shared_with = known.comparison.iter().flat_map(|comparison| return &comparison.shared).take(MOST_SHARING);
        let now: Vec<String> = shared_with.map(|(id, count)| return format!("{} with {}", counted(*count, "file", "files"), around.name(id))).collect();
        let text = format!("{}. {end}", as_sentence(&format!("it {shared}")).trim_end_matches('.'));
        notice(ui, Icon::Warning, colors.warning, &text).explained(hints::import::SHARES.now(now.join("\n")));
    }
    if !known.outline.warnings.is_empty()
    {
        notice_with(ui, Icon::Warning, colors.warning, |ui| {
            let list = LongList::new(ui, "package_warnings", [known.outline.warnings.len(), FIRST_WARNINGS]);
            for warning in known.outline.warnings.iter().take(list.shown(ui))
            {
                ui.add(egui::Label::new(as_sentence(warning)).wrap()).explained(&hints::import::PACKAGE_WARNING);
            }
            list.more_button(ui);
        });
    }
}

/// The parts that can be left out. A choice reads the package again.
fn options_of(ui: &mut egui::Ui, package: &mut TrayPackage)
{
    let Some(known) = package.known.as_ref().filter(|known| return !known.outline.options.is_empty()) else
    {
        return;
    };
    let can_choose = matches!(package.step, TrayStep::Ready | TrayStep::Waiting | TrayStep::Reading);
    let mut chosen = None;
    let options = &known.outline.options;
    let taken = options.iter().filter(|option| return package.is_chosen(option)).count();
    // Those that stand for each other come first, each group on a line of its own.
    let groups = groups_of(options);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = CONTROL_GAP;
        overline(ui, hints::import::PARTS.named(format!("Parts to choose from  \u{b7}  {taken} of {}", options.len())));
        ui.add_enabled_ui(can_choose, |ui| {
            for group in &groups
            {
                let is_one_of = group.iter().any(|option| return !option.alternatives.is_empty());
                let list = LongList::new(ui, group.first().map_or("", |first| return &first.source), [group.len(), FIRST_OPTIONS]);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(CONTROL_GAP);
                    if is_one_of
                    {
                        ui.label(theme::muted(ui, "One of")).explained(&hints::import::ONE_OF);
                    }
                    for option in group.iter().take(list.shown(ui))
                    {
                        let mut is_on = package.is_chosen(option);
                        let icon = if is_on { Icon::Check } else { Icon::Plus };
                        let now = format!("{}, {}", counted(option.files, "file", "files"), if is_on { "chosen" } else { "left out" });
                        let said = hints::import::PART.named(&option.source).now(now).refused(if can_choose { "" } else { "Parts can be chosen only before the import" });
                        if toggle(ui, &mut is_on, icon, short_name(option, options)).explained(said).clicked()
                        {
                            chosen = Some((option.source.clone(), is_on));
                        }
                    }
                });
                list.more_button(ui);
            }
        });
    });
    if let Some((source, is_on)) = chosen
    {
        package.choose_option(&source, is_on);
    }
}

/// The parts in groups: those that stand for each other together, and then all others.
fn groups_of(options: &[PackageOption]) -> Vec<Vec<&PackageOption>>
{
    let mut groups: Vec<Vec<&PackageOption>> = Vec::new();
    for option in options.iter().filter(|option| return !option.alternatives.is_empty())
    {
        let is_among = |group: &&mut Vec<&PackageOption>| return group.iter().any(|other| return other.alternatives.contains(&option.source));
        match groups.iter_mut().find(is_among)
        {
            Some(group) => group.push(option),
            None => groups.push(vec![option]),
        }
    }
    let alone: Vec<&PackageOption> = options.iter().filter(|option| return option.alternatives.is_empty()).collect();
    if !alone.is_empty()
    {
        groups.push(alone);
    }
    return groups;
}

/// The last folder of a part, or all of its path where another part ends the same.
fn short_name<'a>(option: &'a PackageOption, all: &[PackageOption]) -> &'a str
{
    let last = |source: &'a str| return source.rsplit('/').next().unwrap_or(source);
    let name = last(&option.source);
    let is_shared = all.iter().any(|other| return other.source != option.source && other.source.rsplit('/').next() == Some(name));
    return if is_shared { &option.source } else { name };
}

/// The files, the texts and what else came with it, one of them at a time.
fn sides_of_package(ui: &mut egui::Ui, package: &mut TrayPackage, around: &Around, fills: bool, asks: &mut Vec<ImportAsk>)
{
    let imported = match &package.step
    {
        TrayStep::Done(id) => Some(id.clone()),
        _ => None,
    };
    let TrayPackage { known, side, folds, .. } = package;
    let Some(known) = known else
    {
        return;
    };
    let brought = known.comparison.as_ref().map_or(0, |comparison| return comparison.entries.len());
    let sides = [
        (PackageSide::Files, &hints::import::SIDE_FILES, brought),
        (PackageSide::Steps, &hints::import::SIDE_STEPS, known.outline.steps.len()),
        (PackageSide::Texts, &hints::import::SIDE_TEXTS, known.outline.texts.len()),
        (PackageSide::Advice, &hints::import::SIDE_ADVICE, known.proposals.len()),
        (PackageSide::LeftOut, &hints::import::SIDE_LEFT_OUT, known.left_out()),
    ];
    // What it had may be gone after another choice of its parts.
    if sides.iter().any(|(own, _, count)| return own == side && *count == 0)
    {
        *side = PackageSide::Files;
    }
    let mut fold = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(CONTROL_GAP);
        for (own, hint, count) in sides
        {
            if count > 0 || own == PackageSide::Files
            {
                choice(ui, side, own, hint.name, Some(count)).explained(hint);
            }
        }
        if *side == PackageSide::Files && brought > 0
        {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::CloseAll, &hints::content::CLOSE_ALL).clicked()
                {
                    fold = Some(false);
                }
                if icon_button(ui, Icon::OpenAll, &hints::content::OPEN_ALL).clicked()
                {
                    fold = Some(true);
                }
            });
        }
    });
    if *side == PackageSide::Files
    {
        let Some(comparison) = &mut known.comparison else
        {
            return;
        };
        if let Some(is_open) = fold
        {
            comparison.listed.fold_all(folds, is_open);
        }
        if brought == 0
        {
            told(ui, if known.outline.options.is_empty() { "Nothing of it would get into the game." } else { "Nothing yet: choose a part of it above." });
            return;
        }
        if comparison.kinds.len() > 1
        {
            let kinds: Vec<String> =
                comparison.kinds.iter().take(MOST_KINDS).map(|(kind, count)| return format!("{count} {}", kind.short_label())).collect();
            told_line(ui, &kinds.join("  \u{b7}  ")).explained(&hints::import::KINDS);
        }
        let id = known.outline.mod_id.clone();
        let look = TreeLook { entries: &comparison.entries, names: &comparison.names, pictures: &around.pictures, rules: &[], newcomer: Some(&id) };
        let rows = comparison.listed.rows(folds);
        let height = if fills { ui.available_height() } else { TREE_HEIGHT.min(rows.len() as f32 * 28.0 + 8.0) };
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let mut room = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(area.min, area.size())));
        match tree_list(&mut room, &comparison.listed, &rows, &look, |_| {})
        {
            Some(TreeAsk::Fold { key, is_open }) => comparison.listed.fold(folds, key, is_open),
            Some(TreeAsk::Details(id)) => asks.push(ImportAsk::Details(id)),
            Some(TreeAsk::Winner { .. } | TreeAsk::ByOrder { .. }) | None =>
            {}
        }
        return;
    }
    let mut draw = |ui: &mut egui::Ui| match side
    {
        PackageSide::Texts =>
        {
            let texts: Vec<(&str, &str)> = known.outline.texts.iter().map(|text| return (text.path.as_str(), text.text.as_str())).collect();
            mod_texts(ui, &texts);
        }
        PackageSide::Advice =>
        {
            if let Some(proposal) = readme_advice(ui, &known.proposals, &known.outline.notes, imported.is_some())
            {
                let id = imported.clone().unwrap_or_else(|| return known.outline.mod_id.clone());
                asks.push(ImportAsk::Advice { id, proposal: Box::new(proposal.clone()) });
            }
        }
        PackageSide::Steps => steps_by_hand(ui, &known.outline.steps),
        PackageSide::Files | PackageSide::LeftOut => left_out(ui, known),
    };
    if fills
    {
        show_faded(ui, egui::ScrollArea::vertical().id_salt("package_side").auto_shrink(false), draw);
    }
    else
    {
        draw(ui);
    }
}

/// What another tool has to put into the game.
fn steps_by_hand(ui: &mut egui::Ui, steps: &[ManualPayload])
{
    told(ui, "The manager cannot put these into the game. After the import they stand in the mod's details, where you can tick them off.");
    for step in steps
    {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                Chip::new(&step.tool, false).icon(Icon::Dumbbell).show(ui).explained(hints::import::STEP_TOOL.now(&step.tool));
                ui.add(egui::Label::new(theme::strong(ui, step.path.as_str(), theme::BODY_SIZE)).truncate()).explained(&hints::import::STEP_FILE);
            });
            told(ui, &as_sentence(&step.reason));
            if let Some(evidence) = &step.readme_evidence
            {
                told_line(ui, &format!("\u{201c}{evidence}\u{201d}")).explained(&hints::import::STEP_WORDS);
            }
        });
    }
}

/// The files that do not get into the game: texts, pictures and parts nobody chose.
fn left_out(ui: &mut egui::Ui, known: &KnownPackage)
{
    let files: Vec<_> = known.outline.files.iter().filter(|file| return file.target.is_none()).collect();
    told(ui, "Texts, pictures and parts that were not chosen. They are kept with the mod.");
    let list = LongList::new(ui, "left_out_files", [files.len(), FIRST_LEFT_OUT]);
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        for file in files.iter().take(list.shown(ui))
        {
            let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
            let size = hints::import::LEFT_OUT_FILE.named(human_bytes(file.bytes));
            fact_line(ui, size, &if folder.is_empty() { name.to_string() } else { format!("{name}  \u{b7}  {folder}") });
        }
    });
    list.more_button(ui);
}
