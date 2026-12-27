//! Tests for the manager-owned `ModLoader` profile's name, parent and rendered sections.

use crate::prelude::FixtureValue;
use super::super::FolderLoaderManagedProfileRender;
use super::MODLOADER_TEST_LIMIT;
use crate::prelude::*;
use crate::test_support::LoaderGame;

/// ModLoader reads a section header as exactly `Profiles`, a profile name and a section.
pub(super) const MODLOADER_PROFILE_HEADER_PARTS: usize = 3;

#[test]
fn managed_profile_name_is_prefixed_and_sanitized()
{
    let game = LoaderGame::installed("managed_profile_name_is_prefixed_and_san");
    assert_eq!(
        game.profiles().managed_name("vanilla-plus"),
        "SAMM_vanilla-plus"
    );
    // Spaces and unsafe characters are normalized so the name is safe in an
    // INI header and a -modprof argument.
    let name = game.profiles().managed_name("My Profile!");
    assert!(name.starts_with("SAMM_"));
    assert!(!name.contains(' '));
    assert!(!name.contains('!'));
}

#[test]
fn a_dotted_profile_name_stays_one_modloader_profile()
{
    let game = LoaderGame::installed("a_dotted_profile_name_stays_one_modloade");
    // ModLoader splits `[Profiles.<name>.<section>]` on every dot and
    // ignores a header that is not exactly three parts, and `-modprof`
    // names a profile whole. A profile called `v1.2` was written as
    // `[Profiles.SAMM_v1.2.Priority]`, which ModLoader never read: the
    // run's priorities, ignored mods and ignored files did not apply.
    let managed = game.profiles().managed_name("v1.2");
    assert_ne!(
        managed,
        game.profiles().managed_name("v1_2"),
        "two manager profiles never share one ModLoader profile"
    );
    let mut priorities = BTreeMap::new();
    priorities.insert("early_mod".to_string(), 1);
    let ini = game.profiles().render_managed(FolderLoaderManagedProfileRender {
        existing: None,
        profile: &managed,
        parent: "Default",
        limit: MODLOADER_TEST_LIMIT,
        folder_priorities: &priorities,
        ignore_folders: &["off_mod".to_string()],
        ignore_files: &[],
    })
    .fixture("a new managed profile renders");
    let headers: Vec<&str> = ini
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("[Profiles."))
        .collect();
    assert!(!headers.is_empty(), "{ini}");
    for header in headers
    {
        let parts: Vec<&str> = header.trim_matches(['[', ']']).split('.').collect();
        assert_eq!(parts.len(), MODLOADER_PROFILE_HEADER_PARTS, "ModLoader reads {header} as a profile section");
        assert_eq!(parts.get(1).copied(), Some(managed.as_str()), "{header} names the profile -modprof activates");
    }
}

#[test]
fn managed_profile_from_scratch_writes_config_and_priority_without_folder_config()
{
    let game = LoaderGame::installed("managed_profile_from_scratch_writes_conf");
    let mut priorities = BTreeMap::new();
    priorities.insert("early_mod".to_string(), 1);
    priorities.insert("late_mod".to_string(), MODLOADER_TEST_LIMIT);
    let ini = game.profiles().render_managed(FolderLoaderManagedProfileRender {
        existing: None,
        profile: "SAMM_default",
        parent: "Default",
        limit: MODLOADER_TEST_LIMIT,
        folder_priorities: &priorities,
        ignore_folders: &[],
        ignore_files: &[],
    })
    .expect("the test fixture is created before this assertion reads it");

    assert!(ini.contains("[Profiles.SAMM_default.Config]"));
    assert!(ini.contains("Parents = Default"));
    assert!(ini.contains("[Profiles.SAMM_default.Priority]"));
    assert!(ini.contains("early_mod = 1"));
    assert!(ini.contains("late_mod = 100"));
    // Activation is via -modprof, so the file's default profile is untouched.
    assert!(!ini.contains("[Folder.Config]"));
    // No disabled mods -> no IgnoreMods section.
    assert!(!ini.contains("IgnoreMods"));
}

#[test]
fn managed_profile_writes_ignoremods_for_disabled_folders()
{
    let game = LoaderGame::installed("managed_profile_writes_ignoremods_for_di");
    let mut priorities = BTreeMap::new();
    priorities.insert("enabled_mod".to_string(), MODLOADER_TEST_LIMIT);
    let ignore = vec!["off_mod".to_string(), "also_off".to_string()];
    let ini = game.profiles().render_managed(FolderLoaderManagedProfileRender {
        existing: None,
        profile: "SAMM_default",
        parent: "Default",
        limit: MODLOADER_TEST_LIMIT,
        folder_priorities: &priorities,
        ignore_folders: &ignore,
        ignore_files: &[],
    })
    .expect("the test fixture is created before this assertion reads it");

    assert!(
        ini.contains("[Profiles.SAMM_default.IgnoreMods]"),
        "ini was:\n{ini}"
    );
    assert!(ini.contains("off_mod"));
    assert!(ini.contains("also_off"));
    // Clearing the disabled set removes the IgnoreMods block again.
    let cleared = game.profiles().render_managed(FolderLoaderManagedProfileRender {
        existing: Some(&ini),
        profile: "SAMM_default",
        parent: "Default",
        limit: MODLOADER_TEST_LIMIT,
        folder_priorities: &priorities,
        ignore_folders: &[],
        ignore_files: &[],
    })
    .expect("the test fixture is created before this assertion reads it");
    assert!(
        !cleared.contains("IgnoreMods"),
        "cleared ini was:\n{cleared}"
    );
    assert!(!cleared.contains("off_mod"));
}

#[test]
fn managed_profile_writes_ignorefiles_globs()
{
    let game = LoaderGame::installed("managed_profile_writes_ignorefiles_globs");
    let mut priorities = BTreeMap::new();
    priorities.insert("mod".to_string(), MODLOADER_TEST_LIMIT);
    let ignore_files = vec!["*.dff".to_string(), "to_ignore/bad.txd".to_string()];
    let ini = game.profiles().render_managed(FolderLoaderManagedProfileRender {
        existing: None,
        profile: "SAMM_default",
        parent: "Default",
        limit: MODLOADER_TEST_LIMIT,
        folder_priorities: &priorities,
        ignore_folders: &[],
        ignore_files: &ignore_files,
    })
    .expect("the test fixture is created before this assertion reads it");

    assert!(
        ini.contains("[Profiles.SAMM_default.IgnoreFiles]"),
        "ini was:\n{ini}"
    );
    assert!(ini.contains("*.dff"));
    assert!(ini.contains("to_ignore/bad.txd"));
    // Clearing the globs drops the IgnoreFiles block.
    let cleared = game.profiles().render_managed(FolderLoaderManagedProfileRender {
        existing: Some(&ini),
        profile: "SAMM_default",
        parent: "Default",
        limit: MODLOADER_TEST_LIMIT,
        folder_priorities: &priorities,
        ignore_folders: &[],
        ignore_files: &[],
    })
    .expect("the test fixture is created before this assertion reads it");
    assert!(
        !cleared.contains("IgnoreFiles"),
        "cleared ini was:\n{cleared}"
    );
}

#[test]
fn managed_profile_preserves_user_config_and_leaves_default_active()
{
    let game = LoaderGame::installed("managed_profile_preserves_user_config_an");
    let existing = "\
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Priority]
UserMod = 70
";
    let mut priorities = BTreeMap::new();
    priorities.insert("my_mod".to_string(), MODLOADER_TEST_LIMIT);
    let ini = game.profiles().render_managed(FolderLoaderManagedProfileRender {
        existing: Some(existing),
        profile: "SAMM_default",
        parent: "Default",
        limit: MODLOADER_TEST_LIMIT,
        folder_priorities: &priorities,
        ignore_folders: &[],
        ignore_files: &[],
    })
    .expect("the test fixture is created before this assertion reads it");

    // The user's own profile, active profile, and priorities are untouched.
    assert!(ini.contains("Profile = Default"));
    assert!(ini.contains("UserMod = 70"));
    // Our managed profile is added, inheriting the user's Default.
    assert!(ini.contains("[Profiles.SAMM_default.Config]"));
    assert!(ini.contains("Parents = Default"));
    assert!(ini.contains("[Profiles.SAMM_default.Priority]"));
    assert!(ini.contains("my_mod = 100"));
}

#[test]
fn managed_profile_returns_none_when_already_current()
{
    let game = LoaderGame::installed("managed_profile_returns_none_when_alread");
    let existing = "\
[Profiles.SAMM_default.Config]
Parents = Default

[Profiles.SAMM_default.Priority]
my_mod = 100
";
    let mut priorities = BTreeMap::new();
    priorities.insert("my_mod".to_string(), MODLOADER_TEST_LIMIT);
    assert!(
        game.profiles().render_managed(FolderLoaderManagedProfileRender {
            existing: Some(existing),
            profile: "SAMM_default",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &[],
            ignore_files: &[],
        })
        .is_none()
    );
}

#[test]
fn a_managed_profile_never_inherits_another_managed_profile()
{
    let game = LoaderGame::installed("a_managed_profile_never_inherits_another");
    // ModLoader unions a parent's IgnoreMods into its child. Rendered
    // with `SAMM_pa` left active (an `--activate` run cleaned up with
    // `--keep-ini`), `SAMM_pb` inherited pa's ignore list, so every mod
    // pa disabled was ignored under pb, even one pb enables.
    assert_eq!(game.profiles().managed_parent("SAMM_pa"), "Default");
    assert_eq!(game.profiles().managed_parent("samm_pb"), "Default");
    assert_eq!(game.profiles().managed_parent("MyProfile"), "MyProfile");
    // A Parents line an earlier render wrote is corrected, not kept.
    let existing = "[Profiles.SAMM_pb.Config]\nParents = SAMM_pa\n\n[Folder.Config]\nProfile = SAMM_pa\n";
    let rendered = game.profiles().render_managed(FolderLoaderManagedProfileRender {
        existing: Some(existing),
        profile: "SAMM_pb",
        parent: "Default",
        limit: MODLOADER_TEST_LIMIT,
        folder_priorities: &BTreeMap::new(),
        ignore_folders: &[],
        ignore_files: &[],
    })
    .fixture("the stale parent is rewritten");
    assert!(rendered.contains("[Profiles.SAMM_pb.Config]\nParents = Default\n"), "{rendered}");
    assert!(!rendered.contains("Parents = SAMM_pa"), "{rendered}");
}
