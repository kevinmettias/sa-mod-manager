//! What a change does to a made-up save of Saints Row 2, in which the first
//! missions of each gang are done: what is written without a word, what has to be
//! agreed to, and what is never written.

use super::{ChangePlan, ChangeRequest, Consent};
use crate::capabilities::progress::{ChangeFinding, FindingLevel, ItemMark};
use crate::prelude::{PathBuf, fs};
use crate::workspace::plugin_saves::{read_save, sample_save_for_editing};
use crate::workspace::save_editing::edit::{LayoutEditReport, LayoutPatchOptions};
use crate::workspace::save_editing::route::{SaveRoute, load_route};
use crate::workspace::save_write::OpenedSave;

struct PlayedSave
{
    folder: PathBuf,
    path: PathBuf,
    bytes: Vec<u8>,
    route: SaveRoute,
}

impl PlayedSave
{
    fn copied(name: &str) -> Self
    {
        let folder = std::env::temp_dir().join(format!("sa-mod-manager-change-plan-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("create the folder");
        let path = folder.join("played.bbsave");
        let fixture = crate::test_support::repository_root().join("packages/saints-row-2/fixtures/progress_fixture.bbsave");
        fs::copy(fixture, &path).expect("copy the save");
        let bytes = fs::read(&path).expect("read the save");
        let route = load_route(&path, &bytes, None).expect("the package is there").expect("its layout fits");
        return Self { folder, path, bytes, route };
    }

    fn request<'a>(&'a self, edits: &'a [(String, String)], marks: &'a [ItemMark]) -> ChangeRequest<'a>
    {
        return ChangeRequest { opened: OpenedSave::file(&self.path, &self.bytes), route: Some(&self.route), codec: None, edits, marks };
    }

    /// What there is to say of some marks together.
    fn found(&self, marks: &[ItemMark]) -> Vec<ChangeFinding>
    {
        return ChangePlan::of(&self.request(&[], marks)).expect("the marks can be made").findings;
    }

    fn write(&self, marks: &[ItemMark], agreed: &[&str]) -> Result<LayoutEditReport, String>
    {
        let request = self.request(&[], marks);
        let options = LayoutPatchOptions {
            backup_dir: Some(self.folder.join("backups")),
            game: Some(self.folder.join("game")),
            consent: Consent::to(agreed.iter().map(|name| return (*name).to_string())),
            ..LayoutPatchOptions::default()
        };
        let plan = ChangePlan::of(&request).map_err(|error| return error.to_string())?;
        return plan.write(&request, &options).map_err(|error| return error.to_string());
    }

    fn on_disk(&self) -> Vec<u8>
    {
        return fs::read(&self.path).expect("read the save");
    }

    /// The save as it is on the disk now.
    fn opened_again(&mut self)
    {
        self.bytes = self.on_disk();
    }

    fn is_untouched(&self) -> bool
    {
        return self.on_disk() == self.bytes && !self.folder.join("backups").exists();
    }
}

impl Drop for PlayedSave
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn mission(id: &str, done: bool) -> ItemMark
{
    return ItemMark { category: "missions".to_string(), item: id.to_string(), done };
}

fn owned(edits: &[(&str, &str)]) -> Vec<(String, String)>
{
    return edits.iter().map(|(address, value)| return ((*address).to_string(), (*value).to_string())).collect();
}

fn risky(findings: &[ChangeFinding]) -> Vec<&str>
{
    let risky = findings.iter().filter(|finding| return finding.level == FindingLevel::Risky);
    return risky.map(|finding| return finding.id.as_str()).collect();
}

#[test]
fn what_the_story_offers_now_is_written_without_a_question()
{
    let save = PlayedSave::copied("offered");
    let marks = [mission("rn02", true)];
    assert_eq!(save.found(&marks), []);
    let report = save.write(&marks, &[]).expect("it is written");
    assert_ne!(save.on_disk(), save.bytes);
    let backup = report.backup.expect("a backup is kept");
    assert_eq!(fs::read(backup).expect("read the backup"), save.bytes);
    assert_eq!(report.output, save.path.display().to_string());
}

#[test]
fn a_mission_far_ahead_is_written_only_when_it_is_agreed_to_by_name()
{
    let save = PlayedSave::copied("ahead");
    let marks = [mission("rn03", true)];
    let found = save.found(&marks);
    assert_eq!(risky(&found), ["missions/rn03"], "{found:?}");
    let why = found.first().map(|finding| return finding.why.join(" ")).unwrap_or_default();
    assert!(why.contains("Laundry Day"), "it says what comes first: {why}");

    for agreed in [&[][..], &["missions/rn04"], &["*"]]
    {
        let refusal = save.write(&marks, agreed).expect_err("it was not agreed to");
        assert!(refusal.contains("missions/rn03") && refusal.contains("Laundry Day"), "{refusal}");
        assert!(save.is_untouched(), "after {agreed:?}");
    }
    let report = save.write(&marks, &["missions:rn03"]).expect("it was agreed to");
    assert_ne!(save.on_disk(), save.bytes);
    assert_eq!(risky(&report.findings), ["missions/rn03"], "the report still says it");
}

#[test]
fn a_chain_that_is_marked_together_is_no_risk()
{
    let save = PlayedSave::copied("chain");
    let found = save.found(&[mission("rn03", true), mission("rn02", true)]);
    assert_eq!(risky(&found), [""; 0], "{found:?}");
}

#[test]
fn a_mission_that_others_were_waiting_for_is_not_undone_without_a_word()
{
    let mut save = PlayedSave::copied("undone");
    save.write(&[mission("rn02", true)], &[]).expect("the second mission is written");
    save.opened_again();
    let found = save.found(&[mission("rn01", false)]);
    assert!(risky(&found).contains(&"missions/rn01"), "{found:?}");
    let why: String = found.iter().flat_map(|finding| return finding.why.clone()).collect();
    assert!(why.contains("“Laundry Day”") && why.contains("done, and the story asks for this first"), "{why}");
    let both = save.found(&[mission("rn01", false), mission("rn02", false)]);
    assert!(!both.iter().any(|finding| return finding.why.iter().any(|why| return why.contains("Laundry Day"))), "{both:?}");
}

#[test]
fn a_value_that_is_too_high_stops_the_change_and_the_rest_is_still_told()
{
    let save = PlayedSave::copied("too-high");
    let edits = owned(&[("player.respect_earned", "999999999"), ("player.cash", "5000"), ("no.such.field", "1")]);
    let request = save.request(&edits, &[]);
    assert!(ChangePlan::of(&request).is_err());
    let plan = ChangePlan::for_review(&request).expect("there is something to look at");
    assert!(plan.is_stopped());
    let stops: Vec<&str> =
        plan.findings.iter().filter(|finding| return finding.level == FindingLevel::Stops).map(|finding| return finding.id.as_str()).collect();
    assert_eq!(stops.len(), 2, "{:?}", plan.findings);
    assert!(stops.contains(&"player.respect_earned") && stops.contains(&"no.such.field"), "{stops:?}");
    assert!(plan.fields.iter().any(|change| return change.address == "player.cash"), "{:?}", plan.fields);
    assert!(plan.write(&request, &LayoutPatchOptions::default()).is_err());
    assert!(save.is_untouched());
}

/// The codec refuses a vehicle without a garage and a field it does not know; what is
/// beyond the limits of the package it takes, under names of its own.
#[test]
fn every_edit_that_a_codec_or_the_package_refuses_is_told_and_the_rest_is_planned()
{
    let folder = std::env::temp_dir().join(format!("sa-mod-manager-change-plan-codec-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("create the folder");
    let path = folder.join("GTASAsf1.b");
    let mut bytes = sample_save_for_editing();
    fs::write(&path, &bytes).expect("write the save");
    let codec = read_save(&path, None).expect("a codec reads the save").codec;
    let route = load_route(&path, &bytes, None).expect("the package is there").expect("its layout fits");
    let edits = owned(&[
        ("header.hour", "99"),
        ("player.0.health", "143"),
        ("stored_car.0.model", "411"),
        ("player.0.wanted_level", "3"),
        ("no.such.field", "1"),
        ("player.0.wanted_level", "200"),
        ("player.0.armor", "61"),
    ]);
    let stops = |bytes: &[u8], marks: &[ItemMark]| {
        let request = ChangeRequest { opened: OpenedSave::file(&path, bytes), route: Some(&route), codec: Some(&codec), edits: &edits, marks };
        let plan = ChangePlan::for_review(&request).expect("there is something to look at");
        let stops = plan.findings.iter().filter(|finding| return finding.level == FindingLevel::Stops);
        let stops: Vec<(String, String)> = stops.map(|finding| return (finding.id.clone(), finding.why.join(" "))).collect();
        return (stops, plan.fields.into_iter().map(|change| return (change.address, change.new)).collect::<Vec<_>>());
    };
    let unknown = ItemMark { category: "tags".to_string(), item: "no-such-tag".to_string(), done: true };
    for marks in [&[][..], &[unknown]]
    {
        let (told, planned) = stops(&bytes, marks);
        let mut ids: Vec<&str> = told.iter().map(|(id, _)| return id.as_str()).collect();
        ids.sort_unstable();
        let mut refused = vec!["header.hour", "no.such.field", "player.0.wanted_level", "stored_car.0.model"];
        refused.extend(marks.iter().map(|_| return "tags/no-such-tag"));
        assert_eq!(ids, refused, "{told:?}");
        let why = |id: &str| return told.iter().find(|(told, _)| return told == id).map(|(_, why)| return why.as_str()).unwrap_or_default();
        assert_eq!(why("header.hour"), "Takes at most 23, and 99 is more.");
        assert_eq!(why("player.0.wanted_level"), "Takes at most 6, and 200 is more.", "the last of two values");
        let values = owned(&[("player.0.health", "143"), ("player.0.wanted_level", "3"), ("player.0.armor", "61")]);
        assert!(values.iter().all(|value| return planned.contains(value)), "{planned:?}");
    }
    if let Some(byte) = bytes.get_mut(0x100)
    {
        *byte ^= 0xff;
    }
    let (told, planned) = stops(&bytes, &[]);
    assert_eq!(told.iter().map(|(id, _)| return id.as_str()).collect::<Vec<_>>(), ["save"], "a damaged save is told once: {told:?}");
    assert!(planned.is_empty(), "{planned:?}");
    fs::remove_dir_all(&folder).expect("remove the folder");
}

#[test]
fn what_cannot_be_marked_is_told_by_its_name_and_its_reason()
{
    let save = PlayedSave::copied("unmarkable");
    let marks = [mission("bh02", true), mission("rn02", true)];
    let plan = ChangePlan::for_review(&save.request(&[], &marks)).expect("there is something to look at");
    let [refused] = plan.findings.as_slice() else
    {
        panic!("one finding: {:?}", plan.findings);
    };
    assert_eq!((refused.level, refused.id.as_str()), (FindingLevel::Stops, "missions/bh02"));
    assert!(refused.what.ends_with(": Reunion Tour"), "{refused:?}");
    assert!(refused.why.iter().all(|why| return why.starts_with("The game gives unlocks")), "{refused:?}");
}

#[test]
fn an_edit_to_the_value_that_is_there_is_not_written_and_not_told()
{
    let save = PlayedSave::copied("the-same");
    let held = |address: &str| {
        let annotated = save.route.interpret(&save.bytes).expect("the save is read");
        let field = annotated.fields.iter().find(|field| return field.path == address).expect("the field is there");
        return crate::workspace::save_editing::display::display_field(field);
    };
    let options = || return LayoutPatchOptions { backup_dir: Some(save.folder.join("backups")), ..LayoutPatchOptions::default() };
    let cash = held("player.cash");
    let same = owned(&[("player.cash", &cash)]);
    let request = save.request(&same, &[]);
    let refused = ChangePlan::of(&request).expect("it can be made").write(&request, &options()).expect_err("there is nothing to write");
    assert!(refused.to_string().contains("holds all of it already"), "{refused}");
    assert!(save.is_untouched());

    // Beside a value that does change, it is not told either.
    let style = held("player.style_points");
    let both = owned(&[("player.style_points", &style), ("player.cash", "4242.00")]);
    let plan = ChangePlan::of(&save.request(&both, &[])).expect("it can be made");
    let told: Vec<&str> = plan.fields.iter().map(|change| return change.address.as_str()).collect();
    assert!(told.contains(&"player.cash") && !told.contains(&"player.style_points"), "{told:?}");
    plan.require_a_change().expect("the cash changes");
}

/// A reward is one bit of the save, which the editor knows as unlimited ammunition and the
/// checklist as a reward that was given.
#[test]
fn a_warning_stands_at_the_value_that_brought_it_and_has_its_name()
{
    let save = PlayedSave::copied("blame");
    let reward = "unlocks.rewards[0].unlimited_crib_ammo_shotguns";
    let edits = owned(&[("player.cash", "4242.00"), (reward, "1")]);
    let found = ChangePlan::of(&save.request(&edits, &[])).expect("it can be made").findings;
    assert_eq!(risky(&found), [reward], "{found:?}");
    let what: Vec<&str> = found.iter().filter(|finding| return finding.id == reward).map(|finding| return finding.what.as_str()).collect();
    assert_eq!(what, ["Shotguns"]);
}

#[test]
fn a_rule_between_two_fields_is_told_at_the_field_that_was_edited()
{
    let save = PlayedSave::copied("rule");
    let found = |edits: &[(&str, &str)]| {
        let edits = owned(edits);
        return ChangePlan::of(&save.request(&edits, &[])).expect("it can be made").findings;
    };
    let alone = found(&[("player.respect_available", "8000")]);
    assert_eq!(risky(&alone), ["player.respect_available"], "{alone:?}");
    let together = found(&[("player.respect_available", "8000"), ("player.respect_earned", "8000")]);
    assert_eq!(risky(&together), [""; 0], "{together:?}");
}

#[cfg(windows)]
#[test]
fn nothing_is_written_in_place_while_the_game_runs()
{
    use std::os::windows::process::CommandExt;
    let save = PlayedSave::copied("running");
    let game = save.folder.join("game");
    fs::create_dir_all(&game).expect("create the game");
    let shell = std::env::var("ComSpec").unwrap_or_else(|_| return r"C:\Windows\System32\cmd.exe".to_string());
    let program = game.join("SR2_pc.exe");
    fs::copy(shell, &program).expect("a program that stands for the game");
    let mut running = std::process::Command::new(&program)
        .raw_arg("/C \"ping -n 20 127.0.0.1 >nul\"")
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("start it");
    let marks = [mission("rn02", true)];
    let refused = save.write(&marks, &[]);
    let _ = running.kill();
    let _ = running.wait();
    let refusal = refused.expect_err("the game runs");
    assert!(refusal.contains("is running") && refusal.contains("close it first"), "{refusal}");
    assert!(save.is_untouched());
    save.write(&marks, &[]).expect("the game is closed");
}
