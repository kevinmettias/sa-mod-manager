//! A package on its way through the page: dropped, read, chosen from, imported and on.

use eframe::egui;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use crate::preferences::UiPreferences;
use crate::views::shown_words::{press, shown_words};
use crate::window::{ManagerWindow, TrayStep};

struct Fixture
{
    root: PathBuf,
    window: ManagerWindow,
}

impl Fixture
{
    fn new(name: &str) -> Self
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-import-page-{name}-{}", std::process::id()));
        let game = root.join("game");
        fs::create_dir_all(&game).expect("create fixture");
        fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        let mut window = ManagerWindow::new(game, UiPreferences::default());
        window.reload_state().expect("a new game folder is set up");
        return Self { root, window };
    }

    fn package(&self, name: &str, files: &[&str]) -> PathBuf
    {
        let package = self.root.join(name);
        for path in files
        {
            let file = package.join(path);
            fs::create_dir_all(file.parent().expect("a folder")).expect("create fixture");
            fs::write(file, path).expect("write fixture");
        }
        return package;
    }

    /// Let the window work as it does each frame until nothing is left to do.
    fn settle(&mut self)
    {
        let context = egui::Context::default();
        let started = Instant::now();
        loop
        {
            self.window.poll_task();
            self.window.advance_imports(&context);
            if !self.window.is_busy() && !self.window.import.is_working() && self.window.import.next_to_import().is_none()
            {
                return;
            }
            assert!(started.elapsed() < Duration::from_secs(60), "it never came to an end");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn words(&mut self) -> String
    {
        return shown_words(|context| draw(&mut self.window, context));
    }

    fn press(&mut self, words: &str)
    {
        press(|context| draw(&mut self.window, context), words);
        self.settle();
    }

    fn step(&self, path: &Path) -> TrayStep
    {
        return self.window.import.package(path).expect("it is on the page").step.clone();
    }
}

impl Drop for Fixture
{
    fn drop(&mut self)
    {
        // One that stays behind is no failure of what is tested.
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn draw(window: &mut ManagerWindow, context: &egui::Context)
{
    egui::CentralPanel::default().show(context, |ui| window.import_panel(ui));
}

fn file_names(folder: &Path) -> Vec<String>
{
    let mut names = Vec::new();
    for entry in fs::read_dir(folder).expect("a folder").flatten()
    {
        if entry.path().is_dir()
        {
            names.extend(file_names(&entry.path()));
        }
        else
        {
            names.push(entry.file_name().to_string_lossy().to_string());
        }
    }
    return names;
}

#[test]
fn a_dropped_package_is_told_about_and_then_goes_into_the_library_as_it_was_chosen()
{
    let mut page = Fixture::new("whole-way");
    let files = ["modloader/roads/road.txd", "Optional/Snow/modloader/snow/snow.txd", "Optional/Fog/modloader/fog/fog.txd", "readme.txt"];
    let roads = page.package("Wet Roads", &files);
    page.window.handle_dropped_paths(vec![roads.clone()]);
    page.settle();
    let words = page.words();
    for told in ["Wet Roads", "road.txd", "Snow", "Fog", "Import and switch on"]
    {
        assert!(words.lines().any(|line| return line == told), "{told} is not in {words}");
    }
    assert!(!words.contains("snow.txd"), "nobody chose it yet: {words}");

    page.press("Snow");
    let words = page.words();
    assert!(words.contains("snow.txd") && !words.contains("fog.txd"), "{words}");
    let library = page.window.game_root().join(".sa-mod-manager").join("library");
    assert!(!library.exists() || file_names(&library).is_empty(), "looking at it writes nothing");

    page.press("Import and switch on");
    let TrayStep::Done(id) = page.step(&roads) else
    {
        panic!("{:?}: {}", page.step(&roads), page.window.status);
    };
    assert_eq!(page.window.is_mod_on(&id), Some(true));
    let roots: Vec<String> = page.window.state.mods.iter().flat_map(|item| return &item.config.install_roots).map(|root| return root.source.clone()).collect();
    assert!(roots.iter().any(|root| return root.contains("Snow")) && !roots.iter().any(|root| return root.contains("Fog")), "{roots:?}");
    let words = page.words();
    assert!(words.contains("It is in the library, and on in default."), "{words}");
}

#[test]
fn several_packages_go_in_one_after_another_and_one_that_cannot_does_not_hold_the_others()
{
    let mut page = Fixture::new("several");
    let roads = page.package("Wet Roads", &["modloader/roads/road.txd"]);
    let cars = page.package("New Cars", &["modloader/cars/car.dff"]);
    let broken = page.root.join("cut off.zip");
    fs::write(&broken, b"PK\x03\x04 and no more").expect("write fixture");
    page.window.handle_dropped_paths(vec![broken.clone(), roads.clone(), cars.clone()]);
    page.settle();
    assert_eq!(page.window.import.undecided(), 2);
    let words = page.words();
    assert!(words.contains("This cannot be imported") && words.contains("was not downloaded completely"), "{words}");

    page.press("Import all 2");
    let on = page.window.state.selected_profile.as_ref().map_or(0, |profile| return profile.mods.iter().filter(|entry| return entry.enabled).count());
    assert_eq!(on, 2);
    assert!(matches!(page.step(&broken), TrayStep::Refused(_)));
    page.press("Clear the finished ones");
    assert!(page.window.import.packages.is_empty());
}

#[test]
fn a_package_of_versions_asks_for_one_of_them_first()
{
    let mut page = Fixture::new("versions");
    let roads = page.package("Sharp Roads", &["2K/modloader/roads/road.txd", "4K/modloader/roads/road.txd"]);
    page.window.bring_packages(vec![roads.clone()]);
    page.settle();
    let words = page.words();
    assert!(words.contains("One of") && !words.contains("Import and switch on"), "{words}");
    page.window.ask_for_every_import(true);
    assert_eq!(page.step(&roads), TrayStep::Ready, "it is not imported without that choice");
    page.press("2K");
    page.press("4K");
    page.press("Import and switch on");
    assert!(matches!(page.step(&roads), TrayStep::Done(_)), "{}", page.window.status);
    let roots: Vec<String> = page.window.state.mods.iter().flat_map(|item| return &item.config.install_roots).map(|root| return root.source.clone()).collect();
    assert!(!roots.is_empty() && roots.iter().all(|root| return root.starts_with("4K")), "{roots:?}");
}

#[test]
fn a_mod_can_be_kept_in_the_library_without_being_on()
{
    let mut page = Fixture::new("only-library");
    let roads = page.package("Wet Roads", &["modloader/roads/road.txd"]);
    page.window.bring_packages(vec![roads.clone()]);
    page.settle();
    page.press("Only into the library");
    let TrayStep::Done(id) = page.step(&roads) else
    {
        panic!("{:?}: {}", page.step(&roads), page.window.status);
    };
    assert_eq!(page.window.is_mod_on(&id), None);
    page.press("Switch it on");
    assert_eq!(page.window.is_mod_on(&id), Some(true));
}
