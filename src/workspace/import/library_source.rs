//! Stage a package's files beside a mod's library source and swap them in, keeping the previous source and control files until the import commits.

use super::{ensure_no_reparse_points, log_warn, Path, PathBuf, AppError, fs, copy_tree_contents, extract_archive_to_directory, safe_name, unix_now, ErrorContext, write_bytes_atomic, collect_files_recursive};

pub(super) fn transform_source_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    source_root: &Path,
) -> Result<(), AppError>
{
    let Some(files) = collect_files_recursive(source_root).ok() else
    {
        return Ok(());
    };
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::TransformArchiveEntry)
        {
            continue;
        }
        for file in &files
        {
            let bytes = fs::read(file)?;
            let relative = file
                .strip_prefix(source_root)
                .map_or_else(
                    |_| file.display().to_string(),
                    |relative| relative.to_string_lossy().replace('\\', "/"),
                );
            let response = crate::adapter_codecs::CodecSet::invoke_plugin(
                plugin,
                game_root,
                crate::capabilities::PluginOperation::TransformArchiveEntry.id(),
                &serde_json::json!({
                    "entry": relative,
                    "bytes_hex": crate::adapter_codecs::CodecSet::encode_plugin_hex(&bytes),
                }),
            )?;
            let Some(value) = response.get("bytes_hex") else
            {
                continue;
            };
            if value.is_null()
            {
                continue;
            }
            let Some(text) = value.as_str() else
            {
                return Err(AppError::Usage(format!(
                    "plugin `{}` returned invalid bytes_hex for `{relative}`",
                    plugin.id
                )));
            };
            let transformed = crate::adapter_codecs::CodecSet::decode_plugin_hex(text).map_err(
                |err| {
                    AppError::Usage(format!(
                        "plugin `{}` returned invalid bytes_hex for `{relative}`: {err}",
                        plugin.id
                    ))
                },
            )?;
            if transformed != bytes
            {
                write_bytes_atomic(file, &transformed)?;
            }
        }
    }
    return Ok(());
}

pub(super) const MAX_IMPORT_STAGING_COLLISIONS: usize = 1000;

pub(super) fn stage_import_source(
    package: &Path,
    library_root: &Path,
    package_id: &str,
    game_root: &Path,
) -> Result<PathBuf, AppError>
{
    // A folder reaching outside itself through a link is refused, as a run
    // refuses it, not copied without what the link holds.
    if package.is_dir()
    {
        ensure_no_reparse_points(package)?;
    }
    let staged_source = unique_import_staging_path(library_root, package_id);
    fs::create_dir_all(&staged_source)?;

    let copied = if package.is_dir()
    {
        copy_tree_contents(package, &staged_source)
    }
    else
    {
        extract_archive_to_directory(package, &staged_source)
    };
    // The same mod may arrive packed or unpacked; its files need the same work either way.
    let import_result = copied.and_then(|()| {
        let context = crate::game::GameContext::resolve(game_root);
        let plugins = context
            .plugins_spec()
            .map(|spec| spec.plugins.as_slice())
            .unwrap_or(&[]);
        return transform_source_with_plugins(plugins, game_root, &staged_source);
    });

    if let Err(err) = import_result.and_then(|()| crate::parsing::strip_os_metadata(&staged_source))
    {
        remove_directory_if_exists(&staged_source)?;
        return Err(err);
    }

    return Ok(staged_source);
}

pub(super) fn unique_import_staging_path(library_root: &Path, package_id: &str) -> PathBuf
{
    let base = format!(".pending-source-{}-{}", safe_name(package_id), unix_now());
    for suffix in 0..MAX_IMPORT_STAGING_COLLISIONS
    {
        // literal: allow domain threshold is documented by the surrounding code
        let name = if suffix == 0 {
            base.clone()
        } else {
            format!("{base}-{suffix}")
        };
        let candidate = library_root.join(name);
        if !candidate.exists()
        {
            return candidate;
        }
    }
    return library_root.join(format!("{base}-fallback"));
}

/// Swap in a staged source with no control files to restore: a test helper
/// for the swap itself. Production callers use [`PendingSourceSwap`] so a
/// later failure can put the previous source and control files back.
#[cfg(test)]
pub(crate) fn replace_import_source(
    source_root: &Path,
    staged_source: &Path,
    package_id: &str,
) -> Result<(), AppError>
{
    PendingSourceSwap::begin(source_root, staged_source, package_id, &[])?.commit();
    return Ok(());
}

/// A library source swapped in by an import that has not finished. Until
/// `commit`, the previous source is kept aside and the import's control files
/// (import.json, mod.json) are remembered, so `abandon` returns the mod to
/// exactly its state before the import. Without this, a failure after the
/// swap (re-analysis, the manifest or mod.json write) left the new files
/// beside the old roots, and a run deployed them by roots that do not
/// describe them.
pub(crate) struct PendingSourceSwap
{
    pub(super) source_root: PathBuf,
    pub(super) replaced: Option<PathBuf>,
    pub(super) control_files: Vec<(PathBuf, Option<Vec<u8>>)>,
}

impl PendingSourceSwap
{
    pub(crate) fn begin(
        source_root: &Path,
        staged_source: &Path,
        package_id: &str,
        control_files: &[PathBuf],
    ) -> Result<Self, AppError>
    {
        let mut remembered = Vec::new();
        for path in control_files
        {
            if path.is_file()
            {
                let bytes = fs::read(path).with_context(|| format!("read {}", path.display()))?;
                remembered.push((path.clone(), Some(bytes)));
            }
            else if !path.exists()
            {
                remembered.push((path.clone(), None));
            }
        }
        let replaced_source = replacement_backup_path(source_root, package_id);
        if replaced_source.exists()
        {
            remove_directory_if_exists(&replaced_source)?;
        }
        let had_previous_source = source_root.exists();
        if had_previous_source
        {
            fs::rename(source_root, &replaced_source)?;
        }
        if let Err(err) = fs::rename(staged_source, source_root)
        {
            let previous_source = PreviousSourceState::from_exists(had_previous_source);
            restore_previous_source(source_root, &replaced_source, previous_source)?;
            return Err(AppError::Io(err));
        }
        return Ok(Self {
            source_root: source_root.to_path_buf(),
            replaced: had_previous_source.then_some(replaced_source),
            control_files: remembered,
        });
    }

    /// The import finished: the previous source is no longer needed. Failing
    /// to delete it leaves a `.replaced-source-*` directory gc sweeps.
    pub(crate) fn commit(self)
    {
        if let Some(replaced) = &self.replaced
            && let Err(err) = remove_directory_if_exists(replaced)
        {
            log_warn!("could not remove the replaced library source {}: {err}", replaced.display());
        }
    }

    /// Put back the previous source and control files.
    pub(crate) fn abandon(self) -> Result<(), AppError>
    {
        let previous_source = PreviousSourceState::from_exists(self.replaced.is_some());
        let replaced = self.replaced.clone().unwrap_or_default();
        restore_previous_source(&self.source_root, &replaced, previous_source)?;
        for (path, previous) in &self.control_files
        {
            match previous
            {
                Some(bytes) => {
                    if fs::read(path).ok().as_deref() != Some(bytes.as_slice())
                    {
                        write_bytes_atomic(path, bytes)?;
                    }
                }
                None => {
                    if path.is_file()
                    {
                        fs::remove_file(path)
                            .with_context(|| format!("remove {}", path.display()))?;
                    }
                }
            }
        }
        return Ok(());
    }
}

pub(super) fn replacement_backup_path(source_root: &Path, package_id: &str) -> PathBuf
{
    let parent = source_root.parent().unwrap_or_else(|| Path::new("."));
    return parent.join(format!(
        ".replaced-source-{}-{}",
        safe_name(package_id),
        unix_now()
    ));
}

pub(super) enum PreviousSourceState
{
    Present,
    Absent,
}

impl PreviousSourceState
{
    pub(super) fn from_exists(exists: bool) -> Self
    {
        return if exists { Self::Present } else { Self::Absent };
    }
}

pub(super) fn restore_previous_source(
    source_root: &Path,
    replaced_source: &Path,
    previous_source: PreviousSourceState,
) -> Result<(), AppError>
{
    if source_root.exists()
    {
        remove_directory_if_exists(source_root)?;
    }
    if matches!(previous_source, PreviousSourceState::Present) && replaced_source.exists()
    {
        fs::rename(replaced_source, source_root)?;
    }
    return Ok(());
}

pub(super) fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn response_wat(response: &str) -> String
    {
        let escaped = response.replace('\\', "\\\\").replace('"', "\\\"");
        let length = response.len();
        return format!(
            r#"(module
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (data (i32.const 0) "{escaped}")
                (func (export "run") (param i32 i32) (result i64)
                    (i64.const {length})))"#
        );
    }

    fn plugin_fixture(name: &str, response: &str) -> (PathBuf, crate::capabilities::package_store::ExternalPluginSpec)
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-archive-plugin-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        let module_path = root.join("transform.wasm");
        std::fs::write(&module_path, response_wat(response)).expect("write plugin");
        let plugin = crate::capabilities::package_store::ExternalPluginSpec {
            id: crate::model::CodecId::parse("seventh.archive").expect("valid id"),
            module: "transform.wasm".to_string(),
            contract: crate::capabilities::package_store::MODULE_CONTRACT.to_string(),
            operations: vec!["transform_archive_entry".to_string()],
            module_path,
        };
        return (root, plugin);
    }

    #[test]
    fn an_archive_transform_plugin_rewrites_staged_entries()
    {
        let (root, plugin) = plugin_fixture(
            "rewrite",
            r#"{"bytes_hex":"48454c4c4f"}"#,
        );
        let source = root.join("source");
        std::fs::create_dir_all(source.join("nested")).expect("create source");
        std::fs::write(source.join("nested").join("entry.bin"), b"hello").expect("write entry");
        transform_source_with_plugins(&[plugin], &root, &source).expect("plugin transforms entry");
        let rewritten = std::fs::read(source.join("nested").join("entry.bin")).expect("read entry");
        assert_eq!(rewritten, b"HELLO");
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn a_mod_imported_from_a_folder_goes_through_the_transform_plugin_too()
    {
        let fixture = crate::test_support::test_fixture_root("folder-transform");
        let game = crate::test_support::StubGame {
            id: "transform-game",
            operations: &["transform_archive_entry"],
            needle: "",
            accepted: r#"{"bytes_hex":"48454c4c4f"}"#,
            refused: "{}",
            capabilities: &[],
        };
        game.write(&fixture.join("packages"));
        let game_root = fixture.join("game");
        game.install(&game_root);
        let package = fixture.join("sample");
        std::fs::create_dir_all(&package).expect("create the mod");
        std::fs::write(package.join("entry.bin"), b"hello").expect("write the mod");
        let loaded = crate::test_support::AddedPackages::load(&fixture.join("packages"));

        let staged = stage_import_source(&package, &fixture.join("library"), "sample", &game_root)
            .expect("stage the folder");

        let stored = std::fs::read(staged.join("entry.bin")).expect("read the stored file");
        assert_eq!(stored, b"HELLO");
        let original = std::fs::read(package.join("entry.bin")).expect("read the original");
        assert_eq!(original, b"hello", "the folder it came from is left alone");
        drop(loaded);
        crate::test_support::remove_fixture_tree(&fixture);
    }

    #[test]
    fn an_archive_transform_plugin_with_invalid_hex_is_refused()
    {
        let (root, plugin) = plugin_fixture("invalid", r#"{"bytes_hex":"not-hex"}"#);
        let source = root.join("source");
        std::fs::create_dir_all(&source).expect("create source");
        std::fs::write(source.join("entry.bin"), b"hello").expect("write entry");
        let error = transform_source_with_plugins(&[plugin], &root, &source)
            .expect_err("invalid hex must be rejected");
        assert!(error.to_string().contains("invalid bytes_hex"), "{error}");
        let unchanged = std::fs::read(source.join("entry.bin")).expect("read entry");
        assert_eq!(unchanged, b"hello");
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }
}
