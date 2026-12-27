//! Tests for skip and winner pattern matching and winner claims.

use super::*;

#[test]
fn winner_overrides_suppress_losing_mods()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-winner-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    let winners = WinnerClaims::from_rules(BTreeMap::from([("CLEO/shared.cs".to_string(), "winner".to_string())]));
    let dest = root.join("CLEO").join("shared.cs");
    let losing = CopyPolicy {
        skip: &[],
        winners: Some(&winners),
        winner_provides: None,
        mod_id: "loser",
    };
    assert!(!has_destination_winner_allowance(&losing, &dest, &root));
    let winning = CopyPolicy {
        skip: &[],
        winners: Some(&winners),
        winner_provides: None,
        mod_id: "winner",
    };
    assert!(has_destination_winner_allowance(&winning, &dest, &root));
    let unrelated = root.join("CLEO").join("other.cs");
    assert!(has_destination_winner_allowance(&losing, &unrelated, &root));
    // When the winner's files are known, its claim decides only the files
    // it provides: one it lacks stays with the mod that has it.
    let provides = BTreeMap::from([(
        "winner".to_string(),
        WinnerFiles::Known(BTreeSet::from(["cleo/other-file.cs".to_string()])),
    )]);
    let known = CopyPolicy {
        winner_provides: Some(&provides),
        ..losing
    };
    assert!(
        has_destination_winner_allowance(&known, &dest, &root),
        "a winner that does not provide the file suppresses nothing"
    );
    let provides = BTreeMap::from([(
        "winner".to_string(),
        WinnerFiles::Known(BTreeSet::from(["cleo/shared.cs".to_string()])),
    )]);
    let known = CopyPolicy {
        winner_provides: Some(&provides),
        ..losing
    };
    assert!(!has_destination_winner_allowance(&known, &dest, &root));
    // A winner whose files are only known once extracted keeps its claim;
    // one the run does not deploy (absent) decides nothing.
    let provides = BTreeMap::from([("winner".to_string(), WinnerFiles::Unlisted)]);
    let unlisted = CopyPolicy {
        winner_provides: Some(&provides),
        ..losing
    };
    assert!(!has_destination_winner_allowance(&unlisted, &dest, &root));
    let provides = WinnerProvides::new();
    let left_out = CopyPolicy {
        winner_provides: Some(&provides),
        ..losing
    };
    assert!(has_destination_winner_allowance(&left_out, &dest, &root));
    // Claims name every matching override; reporters and preflight use them
    // to decide the effective winner without re-implementing matching.
    assert_eq!(
        winner_claims(&winners, "CLEO/shared.cs"),
        vec!["winner".to_string()]
    );
    assert!(winner_claims(&winners, "data/other.cs").is_empty());
    let with_name_only = WinnerClaims::from_rules(BTreeMap::from([("shared.cs".to_string(), "winner".to_string())]));
    assert_eq!(
        winner_claims(&with_name_only, "CLEO/shared.cs"),
        vec!["winner".to_string()]
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn skip_patterns_match_names_paths_and_wildcards()
{
    let patterns = vec![
        "script.cs".to_string(),
        "CLEO/optional/*".to_string(),
        "*.ini".to_string(),
    ];
    assert!(should_skip_file(&patterns, Path::new("CLEO/script.cs")));
    assert!(should_skip_file(&patterns, Path::new("CLEO/optional/extra.cs")));
    assert!(should_skip_file(&patterns, Path::new("data/config.ini")));
    assert!(!should_skip_file(&patterns, Path::new("data/handling.cfg")));
    assert!(!should_skip_file(&patterns, Path::new("CLEO/scripts/other.cs")));
}

#[test]
fn a_winner_pattern_written_from_the_game_folder_still_matches()
{
    // A `winners` pattern is a path relative to the game folder, and one
    // typed as such (`./data/handling.cfg`, `/data/handling.cfg`,
    // `.\\data\\handling.cfg`) is stored as typed. The matcher compared it
    // with `data/handling.cfg` literally, so the override never applied
    // and the run copied whichever mod loaded last. `skip_files` patterns
    // already drop that prefix.
    for pattern in a_winner_pattern_written_from_the_game_folder_still_matches_cases()
    {
        assert!(is_winner_pattern_match(pattern, "data/handling.cfg"), "{pattern}");
        assert!(!is_winner_pattern_match(pattern, "data/other.cfg"), "{pattern}");
    }
    assert!(is_winner_pattern_match("./*.cfg", "handling.cfg"));
}

/// Cases for `a_winner_pattern_written_from_the_game_folder_still_matches`, declared apart from the logic that reads them.
pub(super) fn a_winner_pattern_written_from_the_game_folder_still_matches_cases() -> Vec<&'static str>
{
    return vec!["./data/handling.cfg", "/data/handling.cfg", ".\\data\\handling.cfg", "data/handling.cfg"];
}

#[test]
fn skip_and_winner_patterns_fold_case_as_the_file_system_does()
{
    // NTFS folds case beyond ASCII, and the run and content index fold
    // destinations the same way. Patterns were lowered ASCII-only, so a
    // skip or winner typed as `ДАННЫЕ/*` missed `данные/x.dat`: the file
    // the user skipped was copied, and the winner they named lost.
    let skip = vec!["ДАННЫЕ/*".to_string()];
    assert!(should_skip_file(&skip, Path::new("данные/x.dat")), "a skip in another case holds the file back");
    assert!(is_winner_pattern_match("МАШИНА.dff", "models/машина.dff"), "a winner in another case names the file");
    assert!(!should_skip_file(&skip, Path::new("другое/x.dat")), "another folder is not skipped");
}

#[test]
fn a_pattern_ending_in_a_folder_separator_names_the_files_in_that_folder()
{
    // `profile-skip p data/` was stored, but a pattern ending in `/`
    // matched no file, so the folder the user skipped was still copied.
    let skip = vec!["data/".to_string(), "Text\\".to_string()];
    assert!(should_skip_file(&skip, Path::new("data/handling.cfg")), "a file in the folder is skipped");
    assert!(should_skip_file(&skip, Path::new("modloader/m/data/maps/x.ipl")), "wherever a root places the folder");
    assert!(should_skip_file(&skip, Path::new("text/american.gxt")), "a backslash ends a folder too");
    assert!(!should_skip_file(&skip, Path::new("database.dat")), "a file named like the folder is not");
    assert!(is_winner_pattern_match("data/", "data/handling.cfg"), "a winner pattern names the folder's files too");
}
