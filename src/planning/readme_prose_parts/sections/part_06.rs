
    #[test]
    fn usage_advice_and_support_prose_are_not_requirements()
    {
        assert!(is_requirement_advice(
            "you will need to press the key assigned to reload"
        ));
        assert!(is_requirement_advice(
            "settings_menu.ini should contain all info you need."
        ));
        assert!(is_requirement_advice(
            "if you need help or have any questions message me"
        ));
        assert!(is_requirement_advice(
            "you may need something that disables that"
        ));
        assert!(is_requirement_advice("i need to edit their animations"));
        assert!(is_requirement_advice(
            "this version does not fit languages that need ?, download the other on mixmods"
        ));
        assert!(is_requirement_advice(
            "if you have outline_highpriority_text.cs installed, you may want to uninstall it"
        ));
        assert!(is_requirement_advice(
            "to fix it, install the improved animations pack"
        ));
        assert!(is_requirement_advice(
            "your coop partner will look like he also installed this mod in-game even if he didn't install it"
        ));
        assert!(!is_requirement_advice(
            "you need openiv to install these files"
        ));
        assert!(!is_requirement_advice("you will need scripthook installed"));
    }
