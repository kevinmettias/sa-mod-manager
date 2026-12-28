//! Tests of reading an app out of Steam's list of apps.

use super::*;
use crate::test_files::{APP, TestSteam};

#[test]
fn an_entry_tells_who_made_the_game_and_what_belongs_to_it()
{
    let steam = TestSteam::with_game("steam-catalog");
    let catalog = Catalog::open(&steam.client).expect("the list");
    let entry = catalog.entry(APP).expect("an entry that can be read").expect("the app");
    assert_eq!(entry.name.as_deref(), Some("Made-up Game"));
    assert_eq!((entry.developers, entry.publishers), (vec!["Studio".to_string()], vec!["House".to_string()]));
    assert_eq!((entry.reviews, entry.review_percent, entry.metacritic), (Some("Very Positive"), Some(83), None));
    assert_eq!(entry.dlc, ["4712", "4720"]);
    assert_eq!((entry.public_build_id, entry.released_unix), (Some(12), Some(1_600_000_000)));
    assert_eq!(entry.languages, ["english", "german"]);
    assert_eq!((entry.cloud_quota_bytes, entry.changed_unix), (Some(1000), Some(1_700_000_000)));
    assert_eq!(catalog.entry("6").expect("no error"), None);
    steam.remove();
}

#[test]
fn a_list_in_another_form_is_told_and_a_cut_one_does_not_fall_over()
{
    let steam = TestSteam::empty("steam-catalog-broken");
    assert!(Catalog::open(&steam.client).is_err(), "no folder");
    steam.write("appcache/appinfo/appinfo_00.vdf", b"another form of the list, long enough for a head");
    assert!(Catalog::open(&steam.client).is_err(), "another form");
    let whole = crate::test_files::catalog_file(&[(4711, vec![("appinfo", crate::test_files::table(vec![]))])]);
    for length in 0..whole.len()
    {
        steam.write("appcache/appinfo/appinfo_00.vdf", whole.get(..length).expect("a part"));
        if let Ok(catalog) = Catalog::open(&steam.client)
        {
            assert!(!matches!(catalog.entry(APP), Ok(Some(_))), "{length} bytes of {}", whole.len());
        }
    }
    steam.remove();
}
