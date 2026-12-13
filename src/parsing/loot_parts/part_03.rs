
#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the LOOT rules under judgment are what these name.
    const SAMPLE_PLUGIN_COUNT: usize = 3;
    const SAMPLE_TWO: usize = 2;
    const THIRD_INDEX: usize = 2;

    #[test]
    fn merging_documents_unions_rules_and_lets_the_userlist_group_win()
    {
        let mut rules = parse_loot_rules(concat!(
            "plugins:\n",
            "  - name: a.esp\n",
            "    after: [b.esp]\n",
            "    group: base\n",
            "groups:\n",
            "  - name: ui\n",
            "    after: [base]\n",
        ));
        merge_loot_rules(
            &mut rules,
            parse_loot_rules(concat!(
                "plugins:\n",
                "  - name: a.esp\n",
                "    before: [c.esp]\n",
                "    group: ui\n",
            )),
        );
        let plugin = &rules.plugins[0];
        assert_eq!(plugin.after, vec!["b.esp".to_string()]);
        assert_eq!(plugin.before, vec!["c.esp".to_string()]);
        assert_eq!(plugin.group.as_deref(), Some("ui"));
        assert_eq!(rules.groups.len(), 1);
    }

    #[test]
    fn anchors_and_aliases_resolve_shared_ordering_values()
    {
        let text = concat!(
            "plugins:\n",
            "  - name: 'a.esp'\n",
            "    after: &base [b.esp, c.esp]\n",
            "    group: &shared UI\n",
            "  - name: 'd.esp'\n",
            "    after: *base\n",
            "    group: *shared\n",
            "  - name: 'e.esp'\n",
            "    after: [x.esp, *base]\n",
        );
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_PLUGIN_COUNT);
        assert_eq!(rules.plugins[0].after, vec!["b.esp", "c.esp"]);
        assert_eq!(
            rules.plugins[0].group.as_deref(),
            Some("UI"),
            "a scalar anchor is recorded without its token"
        );
        assert_eq!(
            rules.plugins[1].after,
            vec!["b.esp", "c.esp"],
            "a whole-value alias expands to the anchored flow list"
        );
        assert_eq!(rules.plugins[1].group.as_deref(), Some("UI"));
        assert_eq!(
            rules.plugins[THIRD_INDEX].after,
            vec!["x.esp", "b.esp", "c.esp"],
            "an alias inside a flow list splices the anchored items"
        );
    }

    #[test]
    fn a_utf8_bom_does_not_hide_the_first_section()
    {
        let rules = parse_loot_rules("\u{feff}plugins:\n  - name: a.esp\n    after: [b.esp]\n");
        assert_eq!(rules.plugins.len(), 1);
        assert_eq!(rules.plugins[0].name, "a.esp");
        assert_eq!(rules.plugins[0].after, vec!["b.esp".to_string()]);
    }

    #[test]
    fn plugin_rules_support_block_flow_and_ignored_keys()
    {
        let text = "
# LOOT userlist
plugins:
  - name: 'SkyUI.esp'
    after:
      - 'Skyrim.esm'
    before: [\"HUD.esp\", 'MCM.esp']
    req:
      - 'Dawnguard.esm'
    group: 'UI'
    msg:
      - type: warn
        content: 'needs a patch'
        condition: 'file(\"x.esp\")'
    dirty:
      - crc: 0x1234
        util: 'TES5Edit'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), 1);
        let plugin = &rules.plugins[0];
        assert_eq!(plugin.name, "SkyUI.esp");
        assert_eq!(plugin.after, vec!["Skyrim.esm".to_string()]);
        assert_eq!(plugin.before, vec!["HUD.esp".to_string(), "MCM.esp".to_string()]);
        assert_eq!(plugin.required, vec!["Dawnguard.esm".to_string()]);
        assert_eq!(plugin.group.as_deref(), Some("UI"));
    }

    #[test]
    fn group_rules_and_unquoted_scalars_parse()
    {
        let text = "
groups:
  - name: default
    description: 'base'
  - name: Patches
    after:
      - default
    after: [Overhauls]
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.groups.len(), SAMPLE_TWO);
        assert_eq!(rules.groups[0].name, "default");
        assert!(rules.groups[0].after.is_empty());
        assert_eq!(rules.groups[1].name, "Patches");
        assert_eq!(
            rules.groups[1].after,
            vec!["default".to_string(), "Overhauls".to_string()]
        );
    }

    /// Plugin sections in the text forms LOOT users write: a hash that is not
    /// a comment marker, and Windows line endings.
    const SAMPLE_PLUGIN_TEXTS: [(&str, &str, &[&str]); 2] = [
        (
            "plugins:\n  - name: Plugin#1.esp  # not a comment marker\n    after: ['A # B.esp'] # trailing\n",
            "Plugin#1.esp",
            &["A # B.esp"],
        ),
        (
            "plugins:\r\n  - name: 'A.esp'\r\n    after: ['B.esp']\r\n",
            "A.esp",
            &["B.esp"],
        ),
    ];

    #[test]
    fn plugin_text_forms_parse_to_the_same_rule()
    {
        for (text, name, after) in SAMPLE_PLUGIN_TEXTS
        {
            let rules = parse_loot_rules(text);
            assert_eq!(rules.plugins.len(), 1);
            assert_eq!(rules.plugins[0].name, name);
            let expected: Vec<String> = after.iter().map(|entry| entry.to_string()).collect();
            assert_eq!(rules.plugins[0].after, expected);
        }
    }

    #[test]
    fn other_sections_are_ignored()
    {
        let text = "
globals:
  - name: 'Global.esp'
    after: ['Other.esp']
bash_tags:
  - 'C.Climate'
plugins:
  - name: 'Real.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), 1);
        assert_eq!(rules.plugins[0].name, "Real.esp");
    }

    #[test]
    fn nested_ignored_lists_do_not_become_plugins()
    {
        let text = "
plugins:
  - name: 'A.esp'
    msg:
      - type: error
        sub:
          - 'not an entry'
  - name: 'B.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_TWO);
        assert_eq!(rules.plugins[0].name, "A.esp");
        assert_eq!(rules.plugins[1].name, "B.esp");
    }

    #[test]
    fn tab_indentation_parses_entries_and_block_lists()
    {
        let text = "plugins:\n\t- name: 'A.esp'\n\t  after:\n\t    - 'B.esp'\n";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), 1);
        assert_eq!(rules.plugins[0].after, vec!["B.esp".to_string()]);
    }

    #[test]
    fn flow_lists_keep_commas_inside_quoted_items()
    {
        let text = "plugins:\n  - name: 'A.esp'\n    after: ['B, C.esp', \"D,E.esp\"]\n";
        let rules = parse_loot_rules(text);
        assert_eq!(
            rules.plugins[0].after,
            vec!["B, C.esp".to_string(), "D,E.esp".to_string()]
        );
    }

    #[test]
    fn empty_flow_lists_add_no_items()
    {
        let text = "
plugins:
  - name: 'A.esp'
    after: []
    before: [ ]
  - name: 'B.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_TWO);
        assert!(rules.plugins[0].after.is_empty());
        assert!(rules.plugins[0].before.is_empty());
        assert_eq!(rules.plugins[1].name, "B.esp");
    }

    #[test]
    fn double_quoted_hashes_and_trailing_comments_parse()
    {
        let text = "plugins:\n  - name: \"Plugin#2.esp\" # noted\n    after: [\"A#B.esp\"]\n";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins[0].name, "Plugin#2.esp");
        assert_eq!(rules.plugins[0].after, vec!["A#B.esp".to_string()]);
    }

    #[test]
    fn indentationless_block_lists_stay_with_their_entry()
    {
        // YAML allows a block sequence at its key's own indentation, a shape
        // hand-written userlists use; the items are list content, not entries.
        let text = "
plugins:
  - name: 'A.esp'
    after:
    - 'B.esp'
    - 'C.esp'
  - name: 'D.esp'
    before:
    - 'E.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_TWO);
        assert_eq!(
            rules.plugins[0].after,
            vec!["B.esp".to_string(), "C.esp".to_string()]
        );
        assert_eq!(rules.plugins[1].name, "D.esp");
        assert_eq!(rules.plugins[1].before, vec!["E.esp".to_string()]);
    }

    #[test]
    fn indentationless_ignored_lists_do_not_create_entries()
    {
        let text = "
plugins:
  - name: 'A.esp'
    msg:
    - type: warn
      content: 'needs a patch'
  - name: 'B.esp'
";
        let rules = parse_loot_rules(text);
        assert_eq!(rules.plugins.len(), SAMPLE_TWO);
        assert_eq!(rules.plugins[0].name, "A.esp");
        assert!(rules.plugins[0].after.is_empty());
        assert_eq!(rules.plugins[1].name, "B.esp");
    }
}
