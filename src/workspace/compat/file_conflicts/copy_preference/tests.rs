//! Tests for what a preferred pair is told about the files it shares.

use super::super::ProfileConflict;
use super::winners_among;

fn shared(target: &str, winner: &str) -> ProfileConflict
{
    return ProfileConflict {
        target: target.to_string(),
        providers: vec!["alpha".to_string(), "zeta".to_string(), "third".to_string()],
        winner: winner.to_string(),
        winner_override: None,
        decided_by: None,
        protected: None,
        documentation: false,
        mergeable: false,
    };
}

#[test]
fn a_preferred_mod_that_wins_every_shared_file_is_said_to_win()
{
    let winners = winners_among(vec![shared("data/a.cfg", "zeta")], "Zeta", "alpha");
    assert_eq!(winners.summary(), "Zeta's copies win");
    assert!(!winners.needs_winner_rule());
}

#[test]
fn a_file_someone_else_still_wins_is_named_with_the_reason()
{
    let by_strategy = ProfileConflict { decided_by: Some("own-rules".to_string()), ..shared("data/a.cfg", "alpha") };
    let by_rule = ProfileConflict { winner_override: Some("alpha".to_string()), ..shared("data/b.cfg", "alpha") };
    let undecided = ProfileConflict { winner_override: Some("alpha".to_string()), ..shared("data/c.cfg", "") };
    let winners = winners_among(
        vec![by_strategy, by_rule, undecided, shared("data/d.cfg", "third"), shared("data/e.cfg", "zeta")],
        "zeta",
        "alpha",
    );
    let summary = winners.summary();
    for part in [
        "4 of the 5 files they share still do not come from zeta",
        "data/a.cfg comes from alpha (the game's conflict strategy `own-rules` decides it)",
        "data/b.cfg comes from alpha (the profile's winner rules decide it)",
        "data/c.cfg has no winner (the profile's winner rules decide it)",
        "and 1 more",
    ]
    {
        assert!(summary.contains(part), "`{part}` is missing: {summary}");
    }
    assert!(winners.needs_winner_rule());
}

#[test]
fn files_the_pair_does_not_share_or_a_run_never_copies_do_not_count()
{
    let others = ProfileConflict {
        providers: vec!["alpha".to_string(), "third".to_string()],
        ..shared("data/a.cfg", "alpha")
    };
    let protected = ProfileConflict { protected: Some("save".to_string()), ..shared("save1.dat", "alpha") };
    let readme = ProfileConflict { documentation: true, ..shared("readme.txt", "alpha") };
    let winners = winners_among(vec![others, protected, readme], "zeta", "alpha");
    assert_eq!(winners.summary(), "the two mods share no file a run copies");
    assert!(!winners.needs_winner_rule());
}
