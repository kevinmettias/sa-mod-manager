//! The list of findings: what stands where, what is put aside, and what somebody is
//! led to.

use super::*;
use super::super::super::shown_words::{press, shown_words};
use crate::preferences::UiPreferences;
use crate::prelude::{Fact, FixtureValue, collect_doctor_report};
use crate::test_support::test_fixture_root;

fn finding(id: &str, severity: Severity, suppressed: bool) -> Finding
{
    return Finding {
        id: id.to_string(),
        severity,
        category: String::new(),
        title: id.to_string(),
        detail: String::new(),
        evidence: Vec::new(),
        suppressed,
        put_aside: false,
        fact: None,
        suggested_fix: None,
        install_from: None,
    };
}

/// A window over an empty game folder whose check found these.
fn window_with(name: &str, findings: Vec<Finding>) -> (PathBuf, ManagerWindow)
{
    let root = test_fixture_root(name);
    std::fs::create_dir_all(&root).fixture("create the game folder");
    let mut window = ManagerWindow::new(root.clone(), UiPreferences::default());
    let mut report = collect_doctor_report(&root).fixture("the game is checked");
    report.findings = findings;
    window.doctor = Some(report);
    return (root, window);
}

fn draw(window: &mut ManagerWindow, context: &egui::Context)
{
    egui::CentralPanel::default().show(context, |ui| {
        window.verdict_card(ui);
        window.findings_list(ui);
        window.setup_facts(ui);
    });
}

#[test]
fn a_finding_that_was_asked_for_is_opened_once()
{
    let (root, mut window) = window_with("asked-finding", vec![finding("note", Severity::Info, false), finding("warning", Severity::Warning, false)]);
    window.open_finding("warning");
    assert_eq!(window.tab, UiTab::Health);
    let report = window.doctor.take();
    let context = egui::Context::default();
    let mut frame = |window: &mut ManagerWindow| {
        let _ = context.run(egui::RawInput::default(), |context| draw(window, context));
    };
    frame(&mut window);
    assert_eq!(window.asked_finding.as_deref(), Some("warning"), "it waits until the game was checked");
    window.doctor = report;
    frame(&mut window);
    assert_eq!(window.asked_finding, None);
    std::fs::remove_dir_all(root).fixture("remove the game folder");
}

#[test]
fn what_is_only_stated_stands_apart_from_what_is_to_be_read()
{
    let stated = Finding { fact: Some(Fact::new("Program", "Game.exe")), title: "Game.exe found".to_string(), ..finding("exe", Severity::Info, false) };
    let findings = vec![stated, finding("a note", Severity::Info, false), finding("a warning", Severity::Warning, false), finding("harmless", Severity::Warning, true)];
    let (root, mut window) = window_with("facts-apart", findings);
    let report = window.doctor.as_ref().fixture("there is a report");
    let ids = |kind| return of_kind(report, kind, true).map(|(place, finding)| return (place, finding.id.clone())).collect::<Vec<_>>();
    assert_eq!(ids(Told::Fact), [(0, "exe".to_string())]);
    assert_eq!(ids(Told::Note), [(1, "a note".to_string())]);
    assert_eq!(ids(Told::Warning), [(2, "a warning".to_string())]);
    assert_eq!(ids(Told::PutAside), [(3, "harmless".to_string())]);

    let words = shown_words(|context| draw(&mut window, context));
    for told in ["1 thing needs a look", "NEEDS A LOOK", "a warning", "WORTH KNOWING", "a note", "Program", "Game.exe", "1 finding that does not count"]
    {
        assert!(words.contains(told), "{told:?} is missing: {words}");
    }
    assert!(!words.contains("Game.exe found"), "a fact is no line of the list: {words}");
    std::fs::remove_dir_all(root).fixture("remove the game folder");
}

#[test]
fn what_only_mods_need_is_no_warning_while_none_is_on()
{
    let need = Finding { category: "bootstrap".to_string(), ..finding("no loader", Severity::Warning, false) };
    let (root, mut window) = window_with("need-of-mods", vec![need]);
    let words = shown_words(|context| draw(&mut window, context));
    for told in ["Everything is in order", "1 thing is to be set up before the first mod", "BEFORE THE FIRST MOD", "no loader"]
    {
        assert!(words.contains(told), "{told:?} is missing: {words}");
    }
    std::fs::remove_dir_all(root).fixture("remove the game folder");
}

#[test]
fn the_safe_fixes_are_offered_only_when_some_are_waiting()
{
    let (root, mut window) = window_with("safe-fixes", Vec::new());
    assert!(!shown_words(|context| draw(&mut window, context)).contains("safe fix"));
    window.doctor.as_mut().fixture("there is a report").safe_fixes = vec!["ignore one.dat (rule)".to_string(), "ignore two.dat (rule)".to_string()];
    let words = shown_words(|context| draw(&mut window, context));
    assert!(words.contains("Apply 2 safe fixes"), "{words}");
    std::fs::remove_dir_all(root).fixture("remove the game folder");
}

#[test]
fn what_can_be_mended_here_comes_first()
{
    let mendable = Finding { install_from: Some("essentials".to_string()), ..finding("can be mended", Severity::Warning, false) };
    let (root, window) = window_with("mendable-first", vec![finding("found first", Severity::Warning, false), mendable]);
    let report = window.doctor.as_ref().fixture("there is a report");
    assert_eq!(of_kind(report, Told::Warning, true).map(|(place, _)| return place).collect::<Vec<_>>(), [1, 0]);
    std::fs::remove_dir_all(root).fixture("remove the game folder");
}

#[test]
fn a_warning_that_was_put_aside_no_longer_counts_and_can_be_told_again()
{
    let (root, mut window) = window_with("put-aside", vec![finding("a warning", Severity::Warning, false)]);
    press(|context| draw(&mut window, context), "Put aside");
    let words = shown_words(|context| draw(&mut window, context));
    assert!(words.contains("Everything is in order") && words.contains("1 finding that does not count"), "{words}");
    let report = window.doctor.as_ref().fixture("there is a report");
    assert_eq!((report.summary.warnings, report.findings.first().map(|finding| return finding.put_aside)), (0, Some(true)));

    window.put_finding_aside(0, false);
    let words = shown_words(|context| draw(&mut window, context));
    assert!(words.contains("1 thing needs a look"), "{words}");
    std::fs::remove_dir_all(root).fixture("remove the game folder");
}

#[test]
fn a_file_is_shown_only_where_it_is_there()
{
    let root = test_fixture_root("file-of-finding");
    std::fs::create_dir_all(root.join("plugins")).fixture("create the game folder");
    std::fs::write(root.join("plugins/speed.asi"), b"").fixture("write a plugin");
    let with = |evidence: &[&str]| return Finding { evidence: evidence.iter().map(|line| return (*line).to_string()).collect(), ..finding("x", Severity::Warning, false) };
    assert_eq!(file_of(&with(&["a line of a log", "plugins/speed.asi"]), &root), Some(root.join("plugins/speed.asi")));
    assert_eq!(file_of(&with(&["path: plugins/gone.asi"]), &root), None);
    std::fs::remove_dir_all(root).fixture("remove the game folder");
}
