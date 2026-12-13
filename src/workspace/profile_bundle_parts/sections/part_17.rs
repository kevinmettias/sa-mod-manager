    #[test]
    fn a_shared_bundle_cannot_choose_a_program_outside_the_game_to_launch()
    {
        // Which program Play starts is the owner's decision. A shared bundle
        // carried its exporter's launcher, and the launcher may be any
        // absolute path (or a relative one climbing out with `..`), so a
        // bundle naming a shell with arguments ran a command on the
        // importer's machine the first time they pressed Play.
        let root = bundle_root("shared-launcher");
        write_empty_profile(&root, "portable");
        let outside = std::env::current_exe().fixture("an executable outside the game folder");
        let share = |launcher: &str, name: &str| {
            crate::workspace::set_profile_launch_executable(&root, "portable", Some(launcher.to_string()))
                .fixture("set launcher");
            let export = export_profile_bundle(&root, "portable", None).fixture("export");
            let imported = import_profile_bundle(BundleImportRequest {
                game_root: &root,
                bundle_path: Path::new(&export.path),
                name_override: Some(name),
                force: false,
                activate: false,
            })
            .fixture("import");
            let kept = crate::workspace::profile_launch_executable(&root, name).fixture("read launcher");
            return (imported, kept, export.path);
        };

        let outside_text = outside.display().to_string();
        for (launcher, name) in shared_launcher_cases(&outside_text)
        {
            let (imported, kept, _) = share(launcher, name);
            assert_eq!(kept, None, "{launcher} is not carried into the importer's profile");
            assert_eq!(imported.dropped_launcher.as_deref(), Some(launcher), "the import names what it dropped");
        }

        let (imported, kept, _) = share("launcher/play.exe", "inside");
        assert_eq!(kept.as_deref(), Some("launcher/play.exe"), "one of the game's own programs travels");
        assert_eq!(imported.dropped_launcher, None);

        // Restoring the owner's own snapshot keeps their own choice.
        let (_, _, snapshot) = share(&outside_text, "absolute-again");
        import_profile_bundle_keeping(
            &root,
            ProfileBundleRequest {
                bundle_path: Path::new(&snapshot),
                name_override: Some("portable"),
                force: true,
                activate: false,
            },
            &BTreeSet::new(),
        )
        .fixture("restore snapshot");
        assert_eq!(
            crate::workspace::profile_launch_executable(&root, "portable").fixture("read launcher"),
            Some(outside_text.clone())
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

/// How many launcher spellings the fixture tries.
const SHARED_LAUNCHER_COUNT: usize = 2;

/// The launcher values the bundle fixture tries: an absolute outside path and
/// one that climbs out of the game folder.
fn shared_launcher_cases(outside: &str) -> [(&str, &'static str); SHARED_LAUNCHER_COUNT]
{
    return [(outside, "absolute"), ("../../outside.exe", "climbing")];
}
