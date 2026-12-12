
/// What an export writes into its output folder.
const EXPORT_ENTRIES: [&str; 4] = ["files", "assembly.xml", "plan.json", "README.txt"];

pub(crate) fn build_oiv_package(
    request: OivBuildRequest<'_>,
) -> Result<PathBuf, AppError>
{
    let OivBuildRequest {
        source_dir,
        archive,
        destination,
        output,
        includes,
        all_files,
    } = request;
    let archive_rel = validate_relative_path(archive, "archive")?;
    if !archive_rel.to_ascii_lowercase().ends_with(".rpf")
    {
        return Err(AppError::Usage(format!(
            "OpenIV assembly targets an .rpf archive, got `{archive}`"
        )));
    }
    let destination_rel = normalize_relative_destination(destination)?;

    let files_root = output.join("files");
    ensure_replaceable_export_folder(output, source_dir)?;
    if output.exists()
    {
        fs::remove_dir_all(output)?;
    }
    fs::create_dir_all(&files_root)?;

    let mut additions: Vec<(String, String)> = Vec::new();
    for file in collect_files_recursive(source_dir)?
    {
        if !all_files && !oiv_file_is_content(&file, includes)
        {
            continue;
        }
        let relative = file.strip_prefix(source_dir).unwrap_or(&file);
        let relative_text = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("/");
        if relative_text.is_empty()
        {
            continue;
        }
        let copied = files_root.join(relative);
        if let Some(parent) = copied.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&file, &copied)?;
        additions.push((format!("files/{relative_text}"), format!("{destination_rel}{relative_text}")));
    }
    if additions.is_empty()
    {
        return Err(AppError::Usage(format!(
            "no files to package under {}",
            source_dir.display()
        )));
    }
    additions.sort_by(|left, right| left.1.cmp(&right.1));

    write_assembly(output, &archive_rel, &additions)?;
    write_oiv_readme(output, &archive_rel, &destination_rel, &additions)?;
    write_oiv_plan(output, &archive_rel, &destination_rel, &additions)?;
    return Ok(output.to_path_buf());
}

/// A game-relative path that must not escape the install root.
fn validate_relative_path(value: &str, label: &str) -> Result<String, AppError>
{
    let path = path_from_package_root(value)
        .map_err(|err| AppError::Usage(format!("invalid {label} path `{value}`: {err}")))?;
    let text = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/");
    return Ok(text);
}

fn normalize_relative_destination(value: &str) -> Result<String, AppError>
{
    let trimmed = value.trim().replace('\\', "/");
    if trimmed.is_empty() || trimmed == "."
    {
        return Ok(String::new());
    }
    let path = path_from_package_root(&trimmed)
        .map_err(|err| AppError::Usage(format!("invalid destination `{value}`: {err}")))?;
    let text = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/");
    return Ok(if text.is_empty() { String::new() } else { format!("{text}/") });
}

/// An export replaces its output folder, so the folder must be new, empty or
/// a previous export: anything else there (the game folder, a Desktop, a
/// folder holding the mod's own source) is refused before anything is
/// deleted.
fn ensure_replaceable_export_folder(output: &Path, source_dir: &Path) -> Result<(), AppError>
{
    if !output.exists()
    {
        return Ok(());
    }
    if !output.is_dir()
    {
        return Err(AppError::Usage(format!("{} is a file, not an export folder", output.display())));
    }
    if let (Ok(output), Ok(source)) = (output.canonicalize(), source_dir.canonicalize())
        && source.starts_with(&output)
    {
        return Err(AppError::Usage(format!(
            "{} holds the source being exported; choose another output folder",
            output.display()
        )));
    }
    let mut empty = true;
    for entry in fs::read_dir(output)?
    {
        empty = false;
        let name = entry?.file_name().to_string_lossy().to_string();
        if !EXPORT_ENTRIES.iter().any(|export_entry| export_entry.eq_ignore_ascii_case(&name))
        {
            return Err(AppError::Usage(format!(
                "{} holds `{name}`, which an export did not write; choose an empty or new output folder",
                output.display()
            )));
        }
    }
    // Sharing a name with what an export writes is not having been written by
    // one: the owner's own `files` folder would otherwise be deleted whole.
    // Every export writes its assembly.xml.
    // condition-operand: allow: the operand is one yes-or-no question about the path or state it names; a predicate would hold the identical chain one call away from the reader
    if !empty && !output.join("assembly.xml").is_file()
    {
        return Err(AppError::Usage(format!(
            "{} was not written by an export (it has no assembly.xml); choose an empty or new output folder",
            output.display()
        )));
    }
    return Ok(());
}

fn oiv_file_is_content(file: &Path, includes: &[String]) -> bool
{
    let name = file
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let extension = file
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    if DEFAULT_OIV_EXTENSIONS.contains(&extension.as_str())
    {
        return true;
    }
    return includes.iter().any(|include| {
        let token = include.trim().trim_start_matches('.').to_ascii_lowercase();
        !token.is_empty() && (token == extension || token == name)
    });
}

fn write_assembly(
    output: &Path,
    archive: &str,
    additions: &[(String, String)],
) -> Result<(), AppError>
{
    let mut text = String::new();
    text.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    text.push_str("<package version=\"1.0\" target=\"GTAIV\">\n");
    text.push_str("  <!-- Generated by sa-mod-manager. Review in OpenIV before applying. -->\n");
    text.push_str(&format!("  <archive path=\"{}\">\n", xml_escape(archive)));
    for (source, destination) in additions
    {
        text.push_str(&format!(
            "    <add source=\"{}\">{}</add>\n",
            xml_escape(source),
            xml_escape(destination)
        ));
    }
    text.push_str("  </archive>\n");
    text.push_str("</package>\n");
    fs::write(output.join("assembly.xml"), text)?;
    return Ok(());
}

fn write_oiv_readme(
    output: &Path,
    archive: &str,
    destination: &str,
    additions: &[(String, String)],
) -> Result<(), AppError>
{
    let mut text = String::new();
    text.push_str("OpenIV package scaffold\n");
    text.push_str("======================\n\n");
    text.push_str("Generated by sa-mod-manager. Nothing has been written to the game.\n\n");
    text.push_str(&format!("Target archive: {archive}\n"));
    text.push_str(&format!("Destination:    /{destination}\n"));
    text.push_str(&format!("Files:          {}\n\n", additions.len()));
    text.push_str("Steps:\n");
    text.push_str("1. Back up your game's update.rpf (or use OpenIV's own backup).\n");
    text.push_str("2. Open OpenIV in edit mode for GTA IV, then File > Open Package and pick this folder's assembly.xml.\n");
    text.push_str("3. Review the file list OpenIV shows and confirm it matches your intent.\n");
    text.push_str("4. Apply, then run `sa-mod-manager doctor` (or launch) to verify the game starts.\n\n");
    text.push_str("The manager never edits RPF archives itself; this scaffold is the manual hand-off.\n");
    fs::write(output.join("README.txt"), text)?;
    return Ok(());
}

fn write_oiv_plan(
    output: &Path,
    archive: &str,
    destination: &str,
    additions: &[(String, String)],
) -> Result<(), AppError>
{
    let files: Vec<serde_json::Value> = additions
        .iter()
        .map(|(source, target)| {
            serde_json::json!({
                "source": source,
                "target": target,
            })
        })
        .collect();
    let plan = serde_json::json!({
        "version": 1,
        "archive": archive,
        "destination": destination,
        "files": files,
    });
    let text = serde_json::to_string_pretty(&plan)
        .map_err(|err| AppError::Tool(format!("serialize oiv plan: {err}")))?;
    fs::write(output.join("plan.json"), format!("{text}\n"))?;
    return Ok(());
}

fn xml_escape(value: &str) -> String
{
    return value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
}

fn mod_source_root(game_root: &Path, mod_id: &str) -> Result<PathBuf, AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read mod config {}", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid mod json {}: {err}", path.display())))?;
    let Some(source) = value.get("source_root").and_then(serde_json::Value::as_str) else {
        return Err(AppError::Usage(format!(
            "mod `{mod_id}` has no source_root; import it first"
        )));
    };
    return Ok(PathBuf::from(source));
}

/// Decode the predefined XML entities a writer escapes into attribute values
/// and element text, so a destination read back names the real file
/// (`Drum & Bass.wav`, not `Drum &amp; Bass.wav`). `&amp;` is replaced last so
/// a doubly escaped sequence decodes exactly one level, matching XML rules;
/// numeric character references are left as written because writers do not
/// emit them for package paths.
fn xml_unescape(value: &str) -> String
{
    if !value.contains('&')
    {
        return value.to_string();
    }
    return value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn builds_assembly_and_copies_content_files_only()
    {
        let root = test_root("build");
        let source = root.join("source");
        fs::create_dir_all(source.join("models")).expect("create fixture");
        fs::write(source.join("models/car.wdr"), b"wdr").expect("write fixture");
        fs::write(source.join("README.txt"), b"readme").expect("write fixture");
        let output = root.join("pkg");

        build_oiv_package(OivBuildRequest {
            source_dir: &source,
            archive: "update/update.rpf",
            destination: "common/data",
            output: &output,
            includes: &[],
            all_files: false,
        })
        .expect("package builds");

        assert!(output.join("files/models/car.wdr").is_file());
        assert!(!output.join("files/README.txt").exists(), "readme is not RPF content");
        let assembly = fs::read_to_string(output.join("assembly.xml")).expect("read assembly");
        assert!(assembly.contains("<archive path=\"update/update.rpf\">"));
        assert!(assembly.contains("source=\"files/models/car.wdr\">common/data/models/car.wdr<"));
        assert!(!assembly.contains("README.txt"));
        assert!(output.join("plan.json").is_file());
        assert!(output.join("README.txt").is_file());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_export_never_deletes_a_folder_it_did_not_make()
    {
        // The export cleared its output folder with a recursive delete,
        // whatever it held: `--output .` in the game folder, a Desktop, or a
        // folder above the mod's own source was wiped.
        let root = test_root("output-kept");
        let source = root.join("source");
        fs::create_dir_all(source.join("models")).expect("create fixture");
        fs::write(source.join("models/car.wdr"), b"wdr").expect("write fixture");
        let output = root.join("out");
        fs::create_dir_all(&output).expect("create fixture");
        fs::write(output.join("keep.txt"), b"mine").expect("write fixture");
        let export = |output: &Path| {
            return build_oiv_package(OivBuildRequest {
                source_dir: &source,
                archive: "update/update.rpf",
                destination: "common/data",
                output,
                includes: &[],
                all_files: false,
            });
        };

        assert!(export(&output).is_err(), "a folder of other files is refused");
        assert_eq!(fs::read(output.join("keep.txt")).expect("read"), b"mine", "and kept");
        assert!(export(&root).is_err(), "a folder holding the source is refused");
        assert!(source.join("models/car.wdr").is_file(), "the source is kept");

        // A previous export is replaced.
        let previous = root.join("pkg");
        export(&previous).expect("first export");
        export(&previous).expect("export again over it");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_folder_that_only_shares_an_export_name_is_not_deleted()
    {
        // An output folder was taken for an earlier export when every name in
        // it was one an export writes, so a folder holding nothing but the
        // owner's own `files` folder (or a README.txt) passed, and the
        // recursive delete took everything in it. An earlier export always
        // wrote its assembly.xml.
        let root = test_root("output-shares-a-name");
        let source = root.join("source");
        fs::create_dir_all(source.join("models")).expect("create fixture");
        fs::write(source.join("models/car.wdr"), b"wdr").expect("write fixture");
        let output = root.join("out");
        fs::create_dir_all(output.join("files")).expect("create fixture");
        fs::write(output.join("files").join("thesis.docx"), b"mine").expect("write fixture");

        let exported = build_oiv_package(OivBuildRequest {
            source_dir: &source,
            archive: "update/update.rpf",
            destination: "common/data",
            output: &output,
            includes: &[],
            all_files: false,
        });

        assert!(exported.is_err(), "a folder no export wrote is refused");
        assert_eq!(
            fs::read(output.join("files").join("thesis.docx")).expect("the owner's file is kept"),
            b"mine"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn all_files_includes_non_content()
    {
        let root = test_root("all_files");
        let source = root.join("source");
        fs::create_dir_all(&source).expect("create fixture");
        fs::write(source.join("notes.txt"), b"notes").expect("write fixture");
        let output = root.join("pkg");
        build_oiv_package(OivBuildRequest { source_dir: &source, archive: "update/update.rpf", destination: "data", output: &output, includes: &[], all_files: true })
            .expect("package builds");
        assert!(output.join("files/notes.txt").is_file());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn rejects_non_rpf_archive_and_traversal_paths()
    {
        let root = test_root("reject");
        let source = root.join("source");
        fs::create_dir_all(&source).expect("create fixture");
        fs::write(source.join("a.txt"), b"a").expect("write fixture");

        let non_rpf = build_oiv_package(OivBuildRequest { source_dir: &source, archive: "update/update.img", destination: "data", output: &root.join("p1"), includes: &[], all_files: false })
            .expect_err("non-rpf archive refused")
            .to_string();
        assert!(non_rpf.contains(".rpf"));

        let escape = build_oiv_package(OivBuildRequest { source_dir: &source, archive: "../outside.rpf", destination: "data", output: &root.join("p2"), includes: &[], all_files: false })
            .expect_err("archive escape refused")
            .to_string();
        assert!(escape.contains("invalid archive path"));

        let escape_dest = build_oiv_package(OivBuildRequest { source_dir: &source, archive: "update/update.rpf", destination: "../data", output: &root.join("p3"), includes: &[], all_files: false })
            .expect_err("destination escape refused")
            .to_string();
        assert!(escape_dest.contains("invalid destination"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn xml_escapes_file_names()
    {
        assert_eq!(xml_escape("a&b<c>\"d\""), "a&amp;b&lt;c&gt;&quot;d&quot;");
        assert_eq!(
            xml_unescape("a&amp;b&lt;c&gt;&quot;d&quot;"),
            "a&b<c>\"d\""
        );
        // One level only: a doubly escaped ampersand stays a literal sequence.
        assert_eq!(xml_unescape("&amp;amp;"), "&amp;");
    }

    #[test]
    fn exported_package_reads_back_with_unescaped_names()
    {
        let root = test_root("roundtrip");
        let source = root.join("source");
        fs::create_dir_all(source.join("models")).expect("create fixture");
        fs::write(source.join("models/car&co.wdr"), b"wdr").expect("write fixture");
        let output = root.join("pkg");

        build_oiv_package(OivBuildRequest {
            source_dir: &source,
            archive: "update/update.rpf",
            destination: "common/data",
            output: &output,
            includes: &[],
            all_files: false,
        })
        .expect("package builds");
        let summary = inspect_oiv_package(&output).expect("exported package reads back");
        assert_eq!(summary.targets.len(), 1);
        assert_eq!(summary.targets[0].source, "files/models/car&co.wdr");
        assert_eq!(
            summary.targets[0].destination,
            "common/data/models/car&co.wdr"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-oiv-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).expect("create fixture");
        }
        fs::create_dir_all(&root).expect("create fixture");
        return root;
    }
}
