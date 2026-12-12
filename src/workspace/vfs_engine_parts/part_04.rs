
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
