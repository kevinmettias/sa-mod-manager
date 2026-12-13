
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the line diff under judgment is what these name.
    const SAMPLE_PAIR_COUNT: usize = 4;
    const SAMPLE_LINE_COUNT: usize = 2;
    const SECOND_LINE: usize = 2;
    const THIRD_LINE: usize = 3;

    #[test]
    fn decimal_spelling_is_not_a_setting_difference()
    {
        assert_eq!(comparable_setting_value("10.00"), "10");
        assert_eq!(comparable_setting_value("10"), "10");
        assert_eq!(comparable_setting_value("0.10"), "0.1"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(comparable_setting_value("-0.0"), "0");
        assert_eq!(comparable_setting_value(".5"), "0.5"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            comparable_setting_value("1.0, 2.0"),
            "1.0, 2.0",
            "a list of numbers stays text"
        );
        let winner = "[A]\nKey=10\n";
        let loser = "[A]\nKey=10.00\n";
        assert!(
            config_lines_unique_to(winner, loser).is_empty(),
            "the same number in another spelling is not a difference"
        );
    }

    #[test]
    fn inline_semicolon_and_hash_comments_are_not_values()
    {
        // SkyGfx/RagDoll use `;`, CLEO plugins use `#`; both follow whitespace.
        assert_eq!(comparable_setting_value("1\t\t\t# enable"), "1");
        assert_eq!(comparable_setting_value("2 ; note"), "2");
        assert_eq!(comparable_setting_value("#FF00FF"), "#FF00FF", "a colour is data");
        assert_eq!(comparable_setting_value("plain"), "plain");

        let winner = "[A]\nKey=1\t; one\n";
        let loser = "[A]\nKey=1 ; two\n";
        assert!(
            config_lines_unique_to(winner, loser).is_empty(),
            "an annotation change is not a setting change"
        );
    }

    #[test]
    fn repeated_keys_are_reported_one_sided_not_paired_by_guess()
    {
        // timecyc.dat lines start with a token that repeats ten times; pairing
        // the first winner/loser line with that token would invent an override.
        let winner = "50 day-a\n50 day-b\n";
        let loser = "50 night-c\n50 night-d\n";
        let winner_only = lines_unique_to(winner, loser);
        let loser_only = lines_unique_to(loser, winner);
        let pairs = pair_lines_by_key(&winner_only, &loser_only);
        assert_eq!(pairs.len(), SAMPLE_PAIR_COUNT);
        assert!(
            pairs
                .iter()
                .all(|pair| pair.winner.is_none() || pair.loser.is_none()),
            "an ambiguous key never pairs: {pairs:?}"
        );
    }

    #[test]
    fn config_line_identity_ignores_inline_comments_and_separator_spacing()
    {
        let winner = "[MAIN]\nRecoilFix = 1 // note a\nExtraInfo=1 // a\nOther=2\n";
        let loser = "[MAIN]\nRecoilFix=1\nExtraInfo = 1   // note b\nOther=3\n";
        let texts = |lines: Vec<LineAt>| -> Vec<String> {
            lines.into_iter().map(|line| line.text).collect()
        };
        let winner_only = config_lines_unique_to(winner, loser);
        assert_eq!(
            texts(winner_only.clone()),
            vec!["Other=2".to_string()],
            "comment/space-only differences are not overrides"
        );
        let loser_only = config_lines_unique_to(loser, winner);
        assert_eq!(
            texts(loser_only.clone()),
            vec!["Other=3".to_string()]
        );
        let pairs = pair_lines_by_key(&winner_only, &loser_only);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].key, "MAIN/Other");
        assert!(pairs[0].winner.is_some() && pairs[0].loser.is_some());
    }

    #[test]
    fn case_variant_keys_pair_and_equal_values_disappear()
    {
        // Real FusionFix versions spell these two keys with different casing.
        let winner = "[MISC]\nDefaultCameraAngleInTLaD=1\nPedDeathAnimFixFromTBoGT=1\n";
        let loser = "[MISC]\nDefaultCameraAngleInTLAD=0\nPedDeathAnimFixFromTBOGT=1\n";
        let winner_only = config_lines_unique_to(winner, loser);
        assert_eq!(
            winner_only.len(),
            1,
            "the equal value with another key case is not a difference: {winner_only:?}"
        );
        assert_eq!(winner_only[0].text, "DefaultCameraAngleInTLaD=1");
        let loser_only = config_lines_unique_to(loser, winner);
        let pairs = pair_lines_by_key(&winner_only, &loser_only);
        assert_eq!(pairs.len(), 1);
        assert!(
            pairs[0].winner.is_some() && pairs[0].loser.is_some(),
            "case-variant keys pair as one override"
        );
        assert_eq!(
            pairs[0].key, "MISC/DefaultCameraAngleInTLaD",
            "the label keeps the winner's spelling"
        );
    }

    #[test]
    fn a_section_header_ignores_text_after_its_closing_bracket()
    {
        assert_eq!(section_header_name("[LIGHT1] // sirens"), Some("LIGHT1"));
        assert_eq!(section_header_name("  [GLOBAL]  "), Some("GLOBAL"));
        assert_eq!(section_header_name("[A] ; note"), Some("A"));
        assert_eq!(section_header_name("[]"), None);
        assert_eq!(section_header_name("not a header"), None);

        let winner = "[LIGHT1] // sirens\nKey=1\n";
        let loser = "[LIGHT1] ; other note\nKey=1\n";
        assert!(
            config_lines_unique_to(winner, loser).is_empty(),
            "a header's trailing prose is not a changed line"
        );
    }

    #[test]
    fn token_table_field_spacing_is_not_a_record_difference()
    {
        // Two GTA IV handling.dat copies realign most of their shared rows;
        // only different field values are overrides.
        let winner = "[HANDLING]\nPEYOTE  1500.0 3.0 85\nADMIRAL 1700.0\t2.5 75\n";
        let loser = "[HANDLING]\nPEYOTE 1500.0  3.0 85\nADMIRAL   1700.0 2.5 75\n";
        assert!(
            config_lines_unique_to(winner, loser).is_empty(),
            "re-spaced token rows are not overrides"
        );
        assert!(
            lines_unique_to(winner, loser).is_empty(),
            "the same holds for non-config text targets"
        );
        let changed = "[HANDLING]\nPEYOTE 1500.0 3.0 90\n";
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            config_lines_unique_to(changed, loser)
                .into_iter()
                .map(|line| line.text)
                .collect::<Vec<_>>(),
            vec!["PEYOTE 1500.0 3.0 90".to_string()],
            "a changed field still reports"
        );
    }

    #[test]
    fn non_config_text_keeps_its_line_semantics()
    {
        // Config identity strips `//` comments and canonicalises decimals;
        // another text target's lines stay whole, so script data is never
        // mistaken for a setting. Lua's `//` is floor division, not a comment.
        let winner = "x = a // b\nsize = 1.00\n";
        let loser = "x = a // c\nsize = 1.0\n";
        assert_eq!(
            lines_unique_to(winner, loser).len(),
            SAMPLE_LINE_COUNT,
            "both lines differ as text"
        );
    }

    #[test]
    fn unique_lines_carry_their_line_numbers()
    {
        let winner = "setting=1\nonly_winner=yes\nshared=ok\n";
        let loser = "setting=1\nonly_loser=yes\nshared=ok\n";
        let winner_only = lines_unique_to(winner, loser);
        assert_eq!(winner_only.len(), 1);
        assert_eq!(winner_only[0].line, SECOND_LINE);
        assert_eq!(winner_only[0].text, "only_winner=yes");
        let loser_only = lines_unique_to(loser, winner);
        assert_eq!(loser_only[0].text, "only_loser=yes");
    }

    #[test]
    fn config_diff_ignores_comment_only_lines()
    {
        let winner = "# prose\n[general]\nformat=float32\n; more prose\n";
        let loser = "# different prose\n[general]\nformat=int16\n// note\n";
        let unique = config_lines_unique_to(winner, loser);
        assert_eq!(unique.len(), 1);
        assert_eq!(unique[0].text, "format=float32");
        assert_eq!(unique[0].line, THIRD_LINE);
    }

    #[test]
    fn changed_records_pair_by_their_key()
    {
        let winner = "APC 13000.0 4.5\nAVAN 6500.0 3.6\nNEWCAR 1.0\n";
        let loser = "APC 13000.0 2.5\nAVAN 8000.0 3.0\nOLDCAR 9.0\n";
        let lines_unique_to_value = lines_unique_to(loser, winner);
        let lines_unique_to_value_2 = lines_unique_to(winner, loser);
        let pairs = pair_lines_by_key(&lines_unique_to_value_2, &lines_unique_to_value);
        let apc = pairs
            .iter()
            .find(|pair| pair.key == "APC")
            .expect("APC is one override");
        assert_eq!(apc.winner.as_ref().expect("winner line").line, 1);
        assert_eq!(apc.loser.as_ref().expect("loser line").line, 1);
        let added = pairs
            .iter()
            .find(|pair| pair.key == "NEWCAR")
            .expect("NEWCAR is winner-only");
        assert!(added.loser.is_none());
        let removed = pairs
            .iter()
            .find(|pair| pair.key == "OLDCAR")
            .expect("OLDCAR is loser-only");
        assert!(removed.winner.is_none());
    }

    #[test]
    fn settings_pair_by_the_text_before_the_equals_sign()
    {
        let winner = "format=float32\nenable=yes\n";
        let loser = "format=int16\n";
        let winner_only = config_lines_unique_to(winner, loser);
        let loser_only = config_lines_unique_to(loser, winner);
        let pairs = pair_lines_by_key(&winner_only, &loser_only);
        let format = pairs
            .iter()
            .find(|pair| pair.key == "format")
            .expect("format is paired");
        assert!(format.winner.is_some() && format.loser.is_some());
        let enable = pairs
            .iter()
            .find(|pair| pair.key == "enable")
            .expect("enable is winner-only");
        assert!(enable.loser.is_none());
    }

    #[test]
    fn duplicates_report_the_first_line_and_blank_lines_are_ignored()
    {
        let unique = lines_unique_to("a\n\nb\na\n", "b\n");
        assert_eq!(
            unique,
            vec![LineAt {
                line: 1,
                text: "a".to_string(),
                section: None,
                ambiguous_key: true,
            }]
        );
    }

    #[test]
    fn config_lines_are_unique_within_their_section()
    {
        let left = "[A]\nkey=1\n[B]\nkey=1\n";
        let right = "[A]\nkey=1\n";
        let unique = config_lines_unique_to(left, right);
        let repeated = unique
            .iter()
            .find(|line| line.text == "key=1")
            .expect("the [B] copy is not satisfied by the [A] copy");
        assert_eq!(repeated.section.as_deref(), Some("B"));
        let header = unique
            .iter()
            .find(|line| line.text == "[B]")
            .expect("the missing section header is reported");
        assert_eq!(header.section.as_deref(), Some("B"));
    }

    #[test]
    fn settings_pair_only_inside_the_same_section()
    {
        let winner = "[A]\nkey=1\n[B]\nkey=2\n";
        let loser = "[A]\nkey=3\n[B]\nkey=2\n";
        let winner_only = config_lines_unique_to(winner, loser);
        let loser_only = config_lines_unique_to(loser, winner);
        let pairs = pair_lines_by_key(&winner_only, &loser_only);
        let section_pair = pairs
            .iter()
            .find(|pair| pair.key == "A/key")
            .expect("the changed [A] key is paired by section and key");
        assert_eq!(
            section_pair.winner.as_ref().expect("winner line").line,
            SECOND_LINE
        );
        assert_eq!(section_pair.loser.as_ref().expect("loser line").line, SECOND_LINE);
        assert!(
            !pairs.iter().any(|pair| pair.key == "key"),
            "a bare key must not pair across sections: {pairs:?}"
        );
    }
}
