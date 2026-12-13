
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the patch outcome under judgment is what these name.
    const SAMPLE_APPLIED: usize = 2;
    const SAMPLE_APPLIED_WIDE: usize = 4;
    const SAMPLE_APPLIED_NARROW: usize = 3;

    #[test]
    fn key_and_section_matching_ignores_case_and_keeps_file_spelling()
    {
        let text = "[GENERAL]\nQuality=1\n[Episodes]\nQuality=2\n";
        // The indexed all-set-key path, with the patch spelling differing.
        let outcome = apply_line_patches(
            text,
            &[
                key_patch(PatchOperation::SetKey, "QUALITY", Some("3"), Some("general")),
                key_patch(PatchOperation::SetKey, "Quality", Some("4"), Some("EPISODES")),
            ],
        );
        assert_eq!(outcome.applied, SAMPLE_APPLIED);
        assert_eq!(outcome.text, "[GENERAL]\nQuality=3\n[Episodes]\nQuality=4\n");

        // The sequential path (a non-set-key patch forces it) matches the same way.
        let outcome = apply_line_patches(
            text,
            &[
                key_patch(PatchOperation::SetKey, "quality", Some("7"), Some("episodes")),
                patch_document(PatchOperation::AppendLine, None, Some("END")),
            ],
        );
        assert_eq!(outcome.text, "[GENERAL]\nQuality=1\n[Episodes]\nQuality=7\nEND\n");

        let outcome = apply_line_patches(
            text,
            &[key_patch(PatchOperation::RemoveKey, "quality", None, Some("GENERAL"))],
        );
        assert_eq!(outcome.text, "[GENERAL]\n[Episodes]\nQuality=2\n");

        // A missing key lands in the existing section whatever its case.
        let outcome = apply_line_patches(
            text,
            &[key_patch(PatchOperation::SetKey, "NewKey", Some("1"), Some("general"))],
        );
        assert_eq!(
            outcome.text,
            "[GENERAL]\nQuality=1\nNewKey=1\n[Episodes]\nQuality=2\n"
        );
    }

    #[test]
    fn replace_remove_insert_and_append_apply_in_order()
    {
        let text = "APC 1\nBUFFALO 2\nPOLICE 3\n";
        let outcome = apply_line_patches(
            text,
            &[
                patch_document(PatchOperation::ReplaceLine, Some("APC"), Some("APC 9")),
                patch_document(PatchOperation::RemoveLine, Some("BUFFALO"), None),
                patch_document(PatchOperation::InsertAfter, Some("POLICE"), Some("TAXI 4")),
                patch_document(PatchOperation::AppendLine, None, Some("END")),
            ],
        );
        assert_eq!(outcome.applied, SAMPLE_APPLIED_WIDE);
        assert!(outcome.unmatched.is_empty());
        assert_eq!(outcome.text, "APC 9\nPOLICE 3\nTAXI 4\nEND\n");
    }

    #[test]
    fn unmatched_lines_are_reported_not_fatal()
    {
        let outcome = apply_line_patches(
            "one\ntwo\n",
            &[patch_document(PatchOperation::ReplaceLine, Some("absent"), Some("x"))],
        );
        assert_eq!(outcome.applied, 0);
        assert_eq!(outcome.unmatched, vec!["absent".to_string()]);
        assert_eq!(outcome.text, "one\ntwo\n");
    }

    #[test]
    fn set_key_replaces_in_its_section_and_appends_missing_keys()
    {
        let text = "[Audio]\nVolume=0.5\nMusic=0.8\n\n[Video]\nVolume=1.0\n";
        let outcome = apply_line_patches(
            text,
            &[
                key_patch(
                    PatchOperation::SetKey,
                    "Volume",
                    Some("0.9"),
                    Some("Audio"),
                ),
                key_patch(PatchOperation::SetKey, "Fov", Some("75"), Some("Video")),
                key_patch(PatchOperation::RemoveKey, "Music", None, Some("Audio")),
            ],
        );
        assert_eq!(outcome.applied, SAMPLE_APPLIED_NARROW);
        assert!(outcome.unmatched.is_empty());
        // Only the Audio Volume changed; Video keeps its own value.
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            outcome.text,
            "[Audio]\nVolume=0.9\n\n[Video]\nVolume=1.0\nFov=75\n"
        );
    }

    #[test]
    fn set_key_preserves_whitespace_token_tables()
    {
        let text = "INFERNUS 1300.0 0.5\nBANSHEE 1200.0 0.5\n";
        let outcome = apply_line_patches(
            text,
            &[key_patch(
                PatchOperation::SetKey,
                "INFERNUS",
                Some("1400.0 0.6"),
                None,
            )],
        );
        assert_eq!(outcome.text, "INFERNUS 1400.0 0.6\nBANSHEE 1200.0 0.5\n"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(outcome.applied, 1);
    }

    #[test]
    fn key_operations_parse_from_profile_extra_and_validate()
    {
        let extra: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"enbseries.ini":[{"op":"set-key","key":"EnableProxyLibrary","value":"true","section":"[PROXY]"},{"op":"remove-key","key":"Obsolete"}]}}"#,
        )
        .fixture("parse extra");
        let patches = parse_profile_patches(&extra).fixture("valid key patches");
        let proxy = &patches["enbseries.ini"][0];
        assert_eq!(proxy.operation, PatchOperation::SetKey);
        assert_eq!(proxy.key.as_deref(), Some("EnableProxyLibrary"));
        assert_eq!(proxy.value.as_deref(), Some("true"));
        assert_eq!(proxy.section.as_deref(), Some("PROXY"));
        assert_eq!(patches["enbseries.ini"][1].operation, PatchOperation::RemoveKey);

        let missing_value: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"x.ini":[{"op":"set-key","key":"A"}]}}"#,
        )
        .fixture("parse extra");
        assert!(parse_profile_patches(&missing_value).is_err());
    }

    #[test]
    fn patches_parse_from_profile_extra_and_reject_bad_operations()
    {
        let extra: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"common/data/handling.dat":[{"op":"replace-line","match":"APC","line":"APC 9"}]}}"#,
        )
        .fixture("parse extra");
        let patches = parse_profile_patches(&extra).fixture("valid patches");
        assert_eq!(patches["common/data/handling.dat"].len(), 1);

        let bad: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"x":[{"op":"explode"}]}}"#,
        )
        .fixture("parse extra");
        assert!(parse_profile_patches(&bad).is_err());
    }

    /// Two `set-key` values and their optional sections, in application order.
    const SAMPLE_SET_KEY_MIXES: [[(&str, Option<&str>); 2]; 4] = [
        [("1", Some("A")), ("2", Some("A"))],
        [("1", Some("A")), ("2", None)],
        [("1", None), ("2", None)],
        // A section-less insert lands at the end of the file, inside its last
        // section `[A]`, so a later `K [A]` replaces it.
        [("1", None), ("2", Some("A"))],
    ];

    #[test]
    fn a_later_set_key_replaces_a_key_an_earlier_one_inserted()
    {
        // `set-key K=1 [A]` then `set-key K=2 [A]` on a file without K: the
        // sequential path inserts K=1 and then replaces it. The all-set-key
        // fast path resolved both against the original file, inserted both,
        // and INI readers take the first value, so the stale K=1 won.
        let set = |value: &str, section: Option<&str>| {
            return key_patch(PatchOperation::SetKey, "K", Some(value), section);
        };
        let text = "[A]\nX=0\n";
        let fast = apply_line_patches(text, &[set("1", Some("A")), set("2", Some("A"))]);
        assert_eq!(fast.text, "[A]\nX=0\nK=2\n");

        // The fast path must agree with the sequential one (forced here by a
        // trailing append) for every mix, including a section-less set-key
        // that also matches a key inserted into a section.
        let append = LinePatch {
            operation: PatchOperation::AppendLine,
            match_text: None,
            line: Some("; end".to_string()),
            key: None,
            value: None,
            section: None,
        };
        for mix in SAMPLE_SET_KEY_MIXES
        {
            let patches: Vec<LinePatch> = mix
                .iter()
                .map(|(value, section)| set(value, *section))
                .collect();
            let fast = apply_line_patches(text, &patches);
            let mut with_append = patches.clone();
            with_append.push(append.clone());
            let sequential = apply_line_patches(text, &with_append);
            assert_eq!(
                format!("{}; end\n", fast.text),
                sequential.text,
                "fast and sequential paths agree for {patches:?}"
            );
        }
    }

    #[test]
    fn a_utf8_byte_order_mark_does_not_hide_the_first_section_or_key()
    {
        // Notepad saves UTF-8 with a BOM, which decoding keeps. It is not
        // whitespace, so `\u{feff}[PROXY]` was not read as a header: set-key
        // appended a duplicate [PROXY] section and left the real one alone.
        let text = "\u{feff}[PROXY]\r\nEnableProxyLibrary=false\r\n";
        let set = key_patch(PatchOperation::SetKey, "EnableProxyLibrary", Some("true"), Some("PROXY"));
        let fast = apply_line_patches(text, std::slice::from_ref(&set));
        assert_eq!(fast.text, "\u{feff}[PROXY]\r\nEnableProxyLibrary=true\r\n");

        // A mixed batch takes the sequential path; it must agree.
        let append = LinePatch {
            operation: PatchOperation::AppendLine,
            match_text: None,
            line: Some("; patched".to_string()),
            key: None,
            value: None,
            section: None,
        };
        let sequential = apply_line_patches(text, &[set, append]);
        assert_eq!(
            sequential.text,
            "\u{feff}[PROXY]\r\nEnableProxyLibrary=true\r\n; patched\r\n"
        );

        // The first key of a section-less file is found too.
        let first_key = apply_line_patches(
            "\u{feff}Key=1\nOther=2\n",
            &[key_patch(PatchOperation::SetKey, "Key", Some("9"), None)],
        );
        assert_eq!(first_key.text, "\u{feff}Key=9\nOther=2\n");
    }

    #[test]
    fn patching_preserves_windows_line_endings()
    {
        let text = "[A]\r\nK=1\r\nOther=x\r\n";
        let outcome = apply_line_patches(
            text,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.text, "[A]\r\nK=2\r\nOther=x\r\n");

        // A CRLF file without a final newline stays without one.
        let outcome = apply_line_patches(
            "[A]\r\nK=1",
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.text, "[A]\r\nK=2");

        // A mixed set-key batch uses the fast path and must preserve CRLF too.
        let outcome = apply_line_patches(
            "[A]\r\nK=1\r\nJ=1\r\n",
            &[
                key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A")),
                key_patch(PatchOperation::SetKey, "J", Some("2"), Some("A")),
            ],
        );
        assert_eq!(outcome.text, "[A]\r\nK=2\r\nJ=2\r\n");
    }

    #[test]
    fn degenerate_and_hostile_inputs_never_lose_unrelated_lines()
    {
        // Duplicate keys: every occurrence in scope is replaced, and the patch
        // is counted once.
        let duplicate = "[A]\nK=1\nMid=x\nK=1\n";
        let outcome = apply_line_patches(
            duplicate,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.applied, 1);
        assert_eq!(outcome.text, "[A]\nK=2\nMid=x\nK=2\n");

        // A missing final newline stays missing.
        let truncated = "[A]\nK=1";
        let outcome = apply_line_patches(
            truncated,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.text, "[A]\nK=2");

        // A malformed section header is ordinary text, not a scope boundary.
        let malformed = "[A]\n[SECTION\nK=1\n";
        let outcome = apply_line_patches(
            malformed,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.text, "[A]\n[SECTION\nK=2\n");

        // A patch for a section that does not exist appends that section
        // without touching the existing content.
        let missing_section = "[A]\nK=1\n";
        let outcome = apply_line_patches(
            missing_section,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("B"))],
        );
        assert!(outcome.text.starts_with("[A]\nK=1\n"), "{}", outcome.text);
        assert!(outcome.text.contains("[B]\nK=2"), "{}", outcome.text);
        assert_eq!(outcome.applied, 1);

        // A mixed batch keeps patch order: the line replacement runs first and
        // the key patch sees the resulting text.
        let mixed = "[A]\nK=old\nOther=1\n";
        let outcome = apply_line_patches(
            mixed,
            &[
                patch_document(
                    PatchOperation::ReplaceLine,
                    Some("Other=1"),
                    Some("Other=2"),
                ),
                key_patch(PatchOperation::SetKey, "K", Some("new"), Some("A")),
            ],
        );
        assert_eq!(outcome.text, "[A]\nK=new\nOther=2\n");
    }

    const KEY_COUNT: usize = 20_000;
    const TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(20);
    #[test]
    fn a_large_preset_mix_is_indexed_not_quadratic()
    {
        let mut base = String::from("[SECTION]
");
        for index in 0..KEY_COUNT
        {
            base.push_str(&format!("Key{index}=base{index}
"));
        }
        let patches: Vec<LinePatch> = (0..KEY_COUNT)
            .step_by(SAMPLE_APPLIED)
            .map(|index| LinePatch {
                operation: PatchOperation::SetKey,
                match_text: None,
                line: None,
                key: Some(format!("Key{index}")),
                value: Some(format!("overlay{index}")),
                section: Some("SECTION".to_string()),
            })
            .collect();
        let started = std::time::Instant::now();
        let outcome = apply_line_patches(&base, &patches);
        let elapsed = started.elapsed();
        assert_eq!(outcome.applied, KEY_COUNT / SAMPLE_APPLIED);
        assert!(outcome.unmatched.is_empty());
        assert_eq!(outcome.text.lines().count(), base.lines().count());
        assert!(outcome.text.contains("Key0=overlay0"));
        assert!(outcome.text.contains("Key1=base1"));
        assert!(
            elapsed < TIME_LIMIT,
            "a large preset mix took {elapsed:?}; the indexed path is not being used"
        );
    }

    fn patch_document(
        operation: PatchOperation,
        match_text: Option<&str>,
        line: Option<&str>,
    ) -> LinePatch
    {
        return LinePatch {
            operation,
            match_text: match_text.map(str::to_string),
            line: line.map(str::to_string),
            key: None,
            value: None,
            section: None,
        };
    }

    fn key_patch(
        operation: PatchOperation,
        key: &str,
        value: Option<&str>,
        section: Option<&str>,
    ) -> LinePatch
    {
        return LinePatch {
            operation,
            match_text: None,
            line: None,
            key: Some(key.to_string()),
            value: value.map(str::to_string),
            section: section.map(str::to_string),
        };
    }
}
