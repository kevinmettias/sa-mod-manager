//! The skills that the packages ship: none is left out, and none stays short of
//! its highest level once the game is played to the end.

use super::*;
use super::plan::quickest_plan;
use crate::package_store::{PackageRecord, PackageRoots, PackageSet, load_packages};

#[test]
fn every_shipped_skill_can_be_trained_to_the_maximum_after_the_story()
{
    let set = load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: std::path::PathBuf::from("no-such-folder"),
        bundled: crate::test_support::repository_root().join("packages"),
    })
    .expect("load the bundled packages");
    let trained: usize = set.records().iter().map(|record| return check_shipped_skills(&set, record)).sum();
    assert!(trained > 40, "only {trained} skills are shipped");
}

/// How many skills a package has, each of which must hold.
fn check_shipped_skills(set: &PackageSet, record: &PackageRecord) -> usize
{
    let progress = super::super::read_progress(record, &set.codecs_of(&record.id), std::path::Path::new("no-such-game"));
    let progress = progress.unwrap_or_else(|error| panic!("{}: {error}", record.id));
    let Some((progress, skills)) = progress.as_ref().and_then(|progress| return Some((progress, progress.skills.as_ref()?))) else
    {
        return 0;
    };
    let trained: BTreeSet<&str> = skills.skills.iter().map(|skill| return skill.item.category.as_str()).collect();
    for category in progress.categories.iter().filter(|category| return trained.contains(category.id.as_str()))
    {
        for item in &category.items
        {
            let reference = ItemRef { category: category.id.clone(), item: item.id.clone() };
            assert!(skills.skills.iter().any(|skill| return skill.item == reference), "{}: nothing says how to train {}", record.id, item.name);
        }
    }
    for skill in &skills.skills
    {
        // What a mission closes for good is gone by then.
        let lasting: Vec<&Way> = skill.ways.iter().filter(|way| return way.until.is_empty()).collect();
        let plan = quickest_plan(&lasting, 0.0, skill.max);
        let is_unknown = lasting.iter().any(|way| return matches!(way.pace, Pace::Unknown));
        assert!(plan.seconds.is_some() || is_unknown, "{}: {} cannot reach {}", record.id, skill.name, skill.max);
    }
    return skills.skills.len();
}
