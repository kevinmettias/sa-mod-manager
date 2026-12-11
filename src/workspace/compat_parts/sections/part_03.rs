
    #[test]
    fn a_copied_file_and_an_external_step_on_the_same_target_collide()
    {
        let copies = vec![
            (
                "pc/data/timecyclemodifiers2.dat".to_string(),
                vec![
                    "simple_enb".to_string(),
                    "responsive_plus_gta_iv".to_string(),
                ],
            ),
            ("plugins/only.asi".to_string(), vec!["only".to_string()]),
        ];
        // Real GTA IV evidence: the case differs and the path is a game file.
        let steps = vec![
            ManualStepTarget {
                target: "PC/Data/TimecycleModifiers2.dat".to_string(),
                providers: vec!["rivers_of_blood".to_string()],
                chosen: None,
            },
            ManualStepTarget {
                target: "update/update.rpf::common/data/ai/weapons.meta".to_string(),
                providers: vec!["only".to_string()],
                chosen: None,
            },
        ];
        let collisions = cross_kind_collisions_from(&copies, &steps);
        assert_eq!(
            collisions.len(),
            1,
            "only a game file both claimed by a copy and a step collides"
        );
        assert_eq!(collisions[0].target, "PC/Data/TimecycleModifiers2.dat");
        assert_eq!(
            collisions[0].copies,
            vec!["simple_enb".to_string(), "responsive_plus_gta_iv".to_string()]
        );
        assert_eq!(collisions[0].steps, vec!["rivers_of_blood".to_string()]);
    }
