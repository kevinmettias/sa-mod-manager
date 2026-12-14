
    #[test]
    fn an_environment_renders_a_code_page_modloader_ini_in_its_own_encoding()
    {
        // ModLoader writes modloader.ini in the system code page. An
        // environment's copy was read only as UTF-8, so a Russian install's
        // Cyrillic folder names failed the environment's ModLoader render.
        let root = fixture();
        let environment = root.join("environment-under-test");
        let ini = environment.join("modloader").join("modloader.ini");
        fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
        // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
        let cyrillic_name: &[u8] = &[0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4];
        let mut bytes: Vec<u8> = b"[Folder.Config]\r\nProfile = Default\r\n\r\n[Profiles.Default.Priority]\r\n".to_vec();
        bytes.extend(cyrillic_name);
        bytes.extend(b" = 80\r\n");
        fs::write(&ini, &bytes).fixture("write fixture");

        let build = EnvironmentBuild {
            root: &environment,
            game_root: &root,
            profile_name: "p",
        };
        let entry = activate_environment_modloader(&build, &[]).fixture("render the environment's profile");

        assert!(entry.is_some(), "the environment's ModLoader profile is rendered");
        let written = fs::read(&ini).fixture("read the rendered ini");
        assert!(
            written.windows(cyrillic_name.len()).any(|window| window == cyrillic_name),
            "the folder name keeps its CP1251 bytes"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
