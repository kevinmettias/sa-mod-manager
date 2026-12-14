    #[cfg(windows)]
    #[test]
    fn a_folder_the_game_reaches_through_a_junction_is_in_its_environment()
    {
        // Players move a large folder (`audio`, `models`) to another drive and
        // leave a junction in its place. The base walk saw the junction as
        // neither a folder nor a file and skipped it: the environment had none
        // of that folder's files and still verified, so the game started from
        // it without its audio.
        let root = fixture();
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let moved = root.with_extension("moved-audio");
        fs::create_dir_all(moved.join("SFX")).fixture("create the moved folder");
        fs::write(moved.join("SFX").join("GENRL"), b"sound bank").fixture("write a sound bank");
        let junction = |link: &Path, target: &Path| {
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .stdout(std::process::Stdio::null())
                .status()
                .fixture("run mklink");
            assert!(status.success(), "junction {} -> {}", link.display(), target.display());
        };
        junction(&root.join("audio"), &moved);
        // A junction back to the game folder itself must not walk forever.
        junction(&root.join("loop"), &root);

        build_environment(&root, "p").fixture("build");

        let environment = environment_root(&root, "p");
        let copied = environment.join("audio").join("SFX").join("GENRL");
        assert_eq!(fs::read(&copied).ok().as_deref(), Some(&b"sound bank"[..]), "the sound bank is copied");
        let audio = fs::symlink_metadata(environment.join("audio")).fixture("read the copied folder");
        assert!(!audio.file_type().is_symlink(), "a real folder, not a link back to the shared one");
        assert!(!environment.join("loop").exists(), "the junction back to the game folder is not entered");
        // `remove_dir` takes a junction away without touching its target.
        fs::remove_dir(root.join("audio")).fixture("remove the junction");
        fs::remove_dir(root.join("loop")).fixture("remove the loop");
        fs::remove_dir_all(&root).fixture("remove fixture");
        fs::remove_dir_all(&moved).fixture("remove the moved folder");
    }
