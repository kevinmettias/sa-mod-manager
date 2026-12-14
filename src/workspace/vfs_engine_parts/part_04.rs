
#[cfg(test)]
#[cfg(windows)]
mod tests
{
    use super::*;

    #[test]
    fn a_vfs_launch_honours_an_explicit_variant()
    {
        // The documented precedence is: an explicit --variant, then the
        // profile's, then the install's first. Native runs follow it; the VFS
        // launch read only the profile's, so `--variant eflc vfs launch`
        // started GTAIV.exe for a profile without a variant.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-vfs-variant-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("EFLC.exe"), b"exe").fixture("write fixture");
        fs::write(
            state_directory(&root).join("profiles").join("p.json"),
            r#"{"version":1,"name":"p","mods":[]}"#,
        )
        .fixture("write profile");

        let explicit = vfs_launch_executable(&root, "p", Some("eflc")).fixture("resolve");
        assert_eq!(explicit.file_name().and_then(OsStr::to_str), Some("EFLC.exe"));
        let default = vfs_launch_executable(&root, "p", None).fixture("resolve");
        assert_eq!(default.file_name().and_then(OsStr::to_str), Some("GTAIV.exe"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_vfs_launch_keeps_each_launch_argument_whole()
    {
        // The provider takes one argument string, and the launch joined the
        // profile's arguments with spaces: `-mod`, `Real Skybox` reached the
        // game as `-mod`, `Real` and `Skybox`. Each argument is quoted the way
        // Windows splits a command line.
        let arguments: Vec<String> = [
            "-mod",
            "Real Skybox",
            "-path",
            r"C:\Games\My Mods\",
            r#"say "hi""#,
            "",
            r"C:\plain\path",
        ]
        .map(String::from)
        .to_vec();

        let line = provider_arguments(&arguments).fixture("an argument string");

        assert_eq!(
            line,
            r#"-mod "Real Skybox" -path "C:\Games\My Mods\\" "say \"hi\"" "" C:\plain\path"#
        );
        assert_eq!(provider_arguments(&[]), None);
        assert_eq!(windows_split(&format!("game.exe {line}")), arguments, "Windows reads each argument back");
    }

    /// How Windows splits a command line, program name dropped.
    fn windows_split(line: &str) -> Vec<String>
    {
        use std::ffi::c_void;
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "shell32")]
        unsafe extern "system"
        {
            fn CommandLineToArgvW(line: *const u16, count: *mut i32) -> *mut *mut u16;
        }
        #[link(name = "kernel32")]
        unsafe extern "system"
        {
            fn LocalFree(memory: *mut c_void) -> *mut c_void;
        }
        let mut count = 0i32;
        // SAFETY: the wide string is NUL-terminated and outlives the call, and `count` is a live i32.
        let list = unsafe {
            let wide: Vec<u16> = OsStr::new(line).encode_wide().chain(std::iter::once(0)).collect();
            CommandLineToArgvW(wide.as_ptr(), &mut count)
        };
        assert!(!list.is_null(), "CommandLineToArgvW failed");
        let mut parsed = Vec::new();
        for index in 0..usize::try_from(count).fixture("argument count")
        {
            // SAFETY: `list` holds `count` pointers to NUL-terminated UTF-16 strings until LocalFree below.
            let pointer = unsafe { *list.add(index) };
            let mut length = 0;
            // SAFETY: each pointer is NUL-terminated, so reading up to the terminator stays inside it.
            while unsafe { *pointer.add(length) } != 0
            {
                length += 1;
            }
            // SAFETY: `pointer` is valid for `length` UTF-16 units, as counted above.
            let units = unsafe { std::slice::from_raw_parts(pointer, length) };
            parsed.push(String::from_utf16_lossy(units));
        }
        // SAFETY: `list` came from CommandLineToArgvW and is freed once, here.
        unsafe
        {
            LocalFree(list.cast());
        }
        return parsed.into_iter().skip(1).collect();
    }

    #[test]
    fn save_set_precedence_is_shared_then_explicit_then_bound()
    {
        assert_eq!(pick_save_set(SaveManagement::Unmanaged, Some("explicit"), Some("bound".to_string())), None);
        assert_eq!(
            pick_save_set(SaveManagement::Managed, Some("explicit"), Some("bound".to_string())).as_deref(),
            Some("explicit")
        );
        assert_eq!(
            pick_save_set(SaveManagement::Managed, None, Some("bound".to_string())).as_deref(),
            Some("bound")
        );
        assert_eq!(pick_save_set(SaveManagement::Managed, None, None), None);
    }

    #[test]
    fn overwrite_root_is_outside_the_game_root_and_profile_scoped()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-vfs-overwrite-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let first = vfs_overwrite_root(&root, "one");
        let second = vfs_overwrite_root(&root, "two");
        assert!(!first.starts_with(&root), "overwrite root must not live under the game root");
        assert_ne!(first, second);
        assert_eq!(first, vfs_overwrite_root(&root, "one"));
        let segment = first
            .parent()
            .and_then(|parent| parent.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        assert_eq!(segment.len(), SAMPLE_SEGMENT_LEN);
        assert!(segment.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn verifies_mounted_library_sources_and_reports_drift()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-vfs-drift-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = state_directory(&root)
            .join("library")
            .join("m")
            .join("source");
        fs::create_dir_all(&source).fixture("source");
        fs::write(source.join("overlay.txt"), b"original").fixture("file");
        let tree = hash_tree(&source).fixture("hash");
        let manifest = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "file_count": tree.files.len(),
            "total_bytes": tree.total_bytes,
            "source_tree_sha256": tree.tree_sha256,
        });
        fs::write(
            state_directory(&root)
                .join("library")
                .join("m")
                .join("import.json"),
            serde_json::to_string(&manifest).fixture("manifest"),
        )
        .fixture("write");
        let plan = super::super::vfs_plan::VfsMountPlan {
            profile: "p".to_string(),
            game_root: root.display().to_string(),
            mounts: vec![super::super::vfs_plan::VfsMount {
                mod_id: "m".to_string(),
                load_order: 0,
                source: source.display().to_string(),
                target: "".to_string(),
                kind: "direct".to_string(),
            }],
            files: Vec::new(),
            notes: Vec::new(),
        };
        assert!(verify_vfs_drift(&root, &plan, &[]).is_empty());
        fs::write(source.join("overlay.txt"), b"changed").fixture("change");
        let drift = verify_vfs_drift(&root, &plan, &[]);
        assert_eq!(drift.len(), 1);
        assert!(drift[0].contains("changed during the session"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The fixture mod's library at import: two files, eight bytes. One of
    /// them is gone by the launch.
    const IMPORTED_FILES: usize = 2;
    const IMPORTED_BYTES: u64 = 8;

    #[test]
    fn a_vfs_launch_runs_the_profiles_preflight_first()
    {
        // A native run, and an environment build, refuse a profile its
        // preflight blocks. A VFS launch ran no preflight: it mounted a mod
        // whose library had lost files since its import, and a mod awaiting
        // review or missing a requirement launched the same way.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-vfs-preflight-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let library = state.join("library").join("m");
        let source = library.join("source");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(source.join("payload").join("kept.dat"), b"kept").fixture("write fixture");
        let record = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "file_count": IMPORTED_FILES,
            "total_bytes": IMPORTED_BYTES,
        });
        fs::write(library.join("import.json"), record.to_string()).fixture("write fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent")).fixture("create fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": source,
            "enabled": true,
            "install_roots": [
                {"source": "payload", "target": "data", "kind": "modloader", "enabled": true, "optional": false}
            ],
        });
        fs::write(&config_path, config.to_string()).fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            config: config_path,
            ..Default::default()
        });
        write_profile_json(&root, &profile).fixture("write profile");
        let options = VfsLaunchOptions {
            accept_live: false,
            allow_cloud: false,
            verify: false,
            allow_existing_writes: true,
            manage_saves: false,
            save_set: None,
            force: ForceMode::Unforced,
        };

        let refused = launch_profile_via_vfs(&root, "p", options);

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("library drifted"), "{message}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}

#[cfg(not(windows))]
pub(crate) fn probe_vfs_provider(
    _game_root: &Path,
) -> Result<VfsProbeReport, AppError>
{
    return Err(AppError::Usage(
        "the VFS provider is Windows-only".to_string(),
    ));
}
