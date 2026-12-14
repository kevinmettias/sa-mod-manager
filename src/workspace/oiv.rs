use crate::prelude::*;

/// XML construct terminators: `-->`, `]]>` are three bytes, `?>` is two.
const MARKUP_TERMINATOR_BYTES: usize = 3;
const PI_TERMINATOR_BYTES: usize = 2;

/// Fixture values shared by the test modules: the OpenIV assembly under
/// judgment is what these name.
#[cfg(test)]
const SAMPLE_TARGET_COUNT: usize = 3;
#[cfg(test)]
const THIRD_TARGET_INDEX: usize = 2;

/// One file an OpenIV package writes into a game archive.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct OivInstallTarget
{
    pub(crate) archive: String,
    pub(crate) destination: String,
    pub(crate) source: String,
}

/// What an `.oiv` package declares it would write, read from its
/// `assembly.xml`: metadata plus one target per `<add>` element.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct OivPackageSummary
{
    pub(crate) package: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) author: Option<String>,
    pub(crate) targets: Vec<OivInstallTarget>,
}

const OIV_ASSEMBLY_ENTRY: &str = "assembly.xml";
/// Assembly manifests are small; a megabyte is generous and bounds a hostile
/// archive.
const OIV_ASSEMBLY_MAX_BYTES: usize = 1024 * 1024;
const OIV_PATH_SEPARATOR: char = '\\';

/// Human- and key-stable label for one OIV install target: `archive::destination`
/// when the package writes inside an archive, or the bare destination when it
/// writes a loose game file (OpenIV supports both).
pub(crate) fn oiv_target_label(archive: &str, destination: &str) -> String
{
    if archive.is_empty()
    {
        return destination.to_string();
    }
    return format!("{archive}::{destination}");
}

/// Read an OpenIV package's manifest (zip, 7z or folder) and list the archives
/// and destinations it would write, so a manual OpenIV step can say what it
/// actually changes without OpenIV installed.
pub(crate) fn inspect_oiv_package(path: &Path) -> Result<OivPackageSummary, AppError>
{
    let text = read_package_text_file(path, OIV_ASSEMBLY_ENTRY, OIV_ASSEMBLY_MAX_BYTES)?
        .ok_or_else(|| {
            AppError::Usage(format!(
                "{} has no {OIV_ASSEMBLY_ENTRY}; not an OpenIV package",
                path.display()
            ))
        })?;
    let assembly = parse_oiv_assembly(&text);
    return Ok(OivPackageSummary {
        package: path.display().to_string(),
        name: assembly.name,
        version: assembly.version,
        author: assembly.author,
        targets: assembly.targets,
    });
}

struct OivAssembly
{
    name: Option<String>,
    version: Option<String>,
    author: Option<String>,
    targets: Vec<OivInstallTarget>,
}

#[derive(Clone)]
enum OivNode
{
    Tag(OivTag),
    Text(String),
}

#[derive(Clone)]
struct OivTag
{
    name: String,
    attributes: String,
    closing: bool,
    self_closing: bool,
}

#[derive(Default)]
struct OivInside
{
    name: bool,
    author: bool,
    major: bool,
    minor: bool,
}

struct OivAssemblyState
{
    name: Option<String>,
    author: Option<String>,
    major: Option<String>,
    minor: Option<String>,
    /// The `<archive>` elements open at this point, outermost first: an
    /// inner archive lives inside the outer one, so its path continues it.
    archives: Vec<String>,
    add_source: Option<String>,
    inside: OivInside,
    targets: Vec<OivInstallTarget>,
}

fn parse_oiv_assembly(text: &str) -> OivAssembly
{
    let mut state = OivAssemblyState {
        name: None,
        author: None,
        major: None,
        minor: None,
        archives: Vec::new(),
        add_source: None,
        inside: OivInside::default(),
        targets: Vec::new(),
    };
    for node in oiv_nodes(text)
    {
        match node
        {
            OivNode::Tag(tag) => apply_oiv_tag(&mut state, &tag),
            OivNode::Text(value) => apply_oiv_text(&mut state, &value),
        }
    }
    let version = match (state.major, state.minor)
    {
        (Some(major), Some(minor)) => Some(format!("{major}.{minor}")),
        (Some(major), None) => Some(major),
        _ => None,
    };
    return OivAssembly {
        name: state.name,
        version,
        author: state.author,
        targets: state.targets,
    };
}

fn oiv_nodes(text: &str) -> Vec<OivNode>
{
    let mut nodes = Vec::new();
    let mut position = 0;
    while position < text.len()
    {
        let Some(offset) = text[position..].find('<') else
        {
            push_oiv_text(&mut nodes, &text[position..]);
            break;
        };
        let tag_start = position + offset;
        push_oiv_text(&mut nodes, &text[position..tag_start]);
        let rest = &text[tag_start..];
        if let Some(skipped) = oiv_skipped_length(rest)
        {
            position = tag_start + skipped;
            continue;
        }
        let Some(end) = rest.find('>') else
        {
            break;
        };
        nodes.push(OivNode::Tag(parse_oiv_tag(&rest[1..end])));
        position = tag_start + end + 1;
    }
    return nodes;
}

fn push_oiv_text(nodes: &mut Vec<OivNode>, text: &str)
{
    let trimmed = text.trim();
    if !trimmed.is_empty()
    {
        nodes.push(OivNode::Text(xml_unescape(trimmed)));
    }
}

/// Length of a construct that is not an element (comment, CDATA, processing
/// instruction or doctype), or `None` when the text starts with a real tag.
fn oiv_skipped_length(rest: &str) -> Option<usize>
{
    if rest.starts_with("<!--")
    {
        return rest.find("-->").map(|end| end + MARKUP_TERMINATOR_BYTES);
    }
    if rest.starts_with("<![CDATA[")
    {
        return rest.find("]]>").map(|end| end + MARKUP_TERMINATOR_BYTES);
    }
    if rest.starts_with("<?")
    {
        return rest.find("?>").map(|end| end + PI_TERMINATOR_BYTES);
    }
    if rest.starts_with("<!")
    {
        return rest.find('>').map(|end| end + 1);
    }
    return None;
}

fn parse_oiv_tag(body: &str) -> OivTag
{
    let trimmed = body.trim();
    if let Some(name) = trimmed.strip_prefix('/')
    {
        return OivTag {
            name: name.trim().to_string(),
            attributes: String::new(),
            closing: true,
            self_closing: false,
        };
    }
    let (body, self_closing) = match trimmed.strip_suffix('/')
    {
        Some(stripped) => (stripped.trim_end(), true),
        None => (trimmed, false),
    };
    let name_end = body
        .find(|character: char| character.is_whitespace())
        .unwrap_or(body.len());
    return OivTag {
        name: body[..name_end].to_string(),
        attributes: body[name_end..].to_string(),
        closing: false,
        self_closing,
    };
}

fn apply_oiv_tag(state: &mut OivAssemblyState, tag: &OivTag)
{
    match (tag.name.as_str(), tag.closing)
    {
        ("archive", false) =>
        {
            let path = oiv_attribute(&tag.attributes, "path")
                .map(|path| normalize_oiv_path(&path))
                .unwrap_or_default();
            if !tag.self_closing
            {
                state.archives.push(path);
            }
            state.add_source = None;
        }
        ("archive", true) =>
        {
            state.archives.pop();
            state.add_source = None;
        }
        ("add", false) =>
        {
            state.add_source = if tag.self_closing
            {
                None
            }
            else
            {
                oiv_attribute(&tag.attributes, "source").map(|source| normalize_oiv_path(&source))
            };
        }
        ("add", true) => state.add_source = None,
        ("name", false) => state.inside.name = true,
        ("name", true) => state.inside.name = false,
        ("displayName", false) => state.inside.author = true,
        ("displayName", true) => state.inside.author = false,
        ("major", false) => state.inside.major = true,
        ("major", true) => state.inside.major = false,
        ("minor", false) => state.inside.minor = true,
        ("minor", true) => state.inside.minor = false,
        _ => {}
    }
}

fn oiv_attribute(attributes: &str, wanted: &str) -> Option<String>
{
    let pattern = format!("{wanted}=");
    let mut rest = attributes;
    while let Some(position) = rest.find(&pattern)
    {
        let boundary = position == 0
            || rest[..position]
                .chars()
                .next_back()
                .map(|character| character.is_whitespace())
                .unwrap_or(false);
        if boundary
        {
            let after = rest[position + pattern.len()..].trim_start();
            let quote = after.chars().next();
            let quoted = quote.filter(|quote| *quote == '"' || *quote == '\'');
            if let Some(quote) = quoted
            {
                let inner = &after[1..];
                return inner
                    .find(quote)
                    .map(|end| xml_unescape(&inner[..end]));
            }
        }
        rest = &rest[position + pattern.len()..];
    }
    return None;
}

fn apply_oiv_text(state: &mut OivAssemblyState, value: &str)
{
    let value = value.trim();
    if value.is_empty()
    {
        return;
    }
    if let Some(source) = state.add_source.take()
    {
        state.targets.push(OivInstallTarget {
            archive: state
                .archives
                .iter()
                .filter(|path| !path.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join("/"),
            destination: normalize_oiv_path(value),
            source,
        });
        return;
    }
    if state.inside.name && state.name.is_none()
    {
        state.name = Some(value.to_string());
        return;
    }
    if state.inside.author && state.author.is_none()
    {
        state.author = Some(value.to_string());
        return;
    }
    if state.inside.major && state.major.is_none()
    {
        state.major = Some(value.to_string());
        return;
    }
    if state.inside.minor && state.minor.is_none()
    {
        state.minor = Some(value.to_string());
    }
}

pub(crate) fn export_oiv(request: OivExportRequest<'_>) -> Result<PathBuf, AppError>
{
    let source_root = mod_source_root(request.game_root, request.mod_id)?;
    let source_dir = match request.source_subdir
                     {
        Some(subdir) => source_root.join(path_from_package_root(subdir)?),
        None => source_root,
                     };
    if !source_dir.is_dir()
    {
        return Err(AppError::Usage(format!(
            "mod source folder not found: {}",
            source_dir.display()
        )));
    }
    let output = match request.output
                 {
        Some(path) => path.to_path_buf(),
        None => state_directory(request.game_root)
            .join("oiv")
            .join(format!("{}-{}", safe_name(request.mod_id), unix_now())),
                 };
    return build_oiv_package(OivBuildRequest {
        source_dir: &source_dir,
        archive: request.archive,
        destination: request.destination,
        output: &output,
        includes: request.includes,
        all_files: request.all_files,
    });
}

/// Generate an OpenIV `.oiv` package scaffold from an imported mod's source.
/// This writes files and `assembly.xml` only; it never touches the game or an
/// RPF. The user reviews/applies it in OpenIV.
pub(crate) struct OivExportRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) mod_id: &'a str,
    pub(crate) archive: &'a str,
    pub(crate) destination: &'a str,
    pub(crate) source_subdir: Option<&'a str>,
    pub(crate) output: Option<&'a Path>,
    /// Extra extensions or file names to include beyond the content defaults.
    pub(crate) includes: &'a [String],
    pub(crate) all_files: bool,
}

/// Content extensions packaged by default. Readmes, URLs and images are not
/// RPF payloads and only bloat the scaffold; `--all-files` overrides this.
const DEFAULT_OIV_EXTENSIONS: [&str; 22] = [
    "asi", "dll", "wdr", "wdd", "wtd", "wft", "dff", "txd", "col", "ide", "ipl",
    "dat", "tbl", "xtbl", "gxt", "lua", "cs", "sco", "ini", "xml", "json", "wpl",
];

fn normalize_oiv_path(value: &str) -> String
{
    let normalized = value.replace(OIV_PATH_SEPARATOR, "/");
    return normalized.trim_start_matches('/').to_string();
}

/// Core builder, kept independent of manager state so it can be tested against
/// plain folders.
/// An OpenIV package to build.
pub(crate) struct OivBuildRequest<'a>
{
    pub(crate) source_dir: &'a Path,
    pub(crate) archive: &'a str,
    pub(crate) destination: &'a str,
    pub(crate) output: &'a Path,
    pub(crate) includes: &'a [String],
    pub(crate) all_files: bool,
}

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
        if !all_files && !is_oiv_file_content(&file, includes)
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

fn is_oiv_file_content(file: &Path, includes: &[String]) -> bool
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
    let value = crate::parsing::read_mod_config_value(&path)?;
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

#[cfg(test)]
mod oiv_inspect_tests
{
    use super::*;

    const ASSEMBLY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<package version="2.0" id="{E875303D}" target="Five">
<metadata>
<name>Realistic Euphoria Reactions</name>
<version>
<major>1</major>
<minor>1</minor>
<tag>Stable</tag>
</version>
<author>
<displayName>ChrisPy</displayName>
</author>
<description><![CDATA[Thanks <for> downloading!]]></description>
</metadata>
<content>
<archive path="update\update.rpf" createIfNotExist="True" type="RPF7">
<add source="tune\physicstasks.ymt">\x64\data\tune\physicstasks.ymt</add>
</archive>
<archive path="common.rpf" createIfNotExist="True" type="RPF7">
<add source="common\pedhealth.meta">\data\pedhealth.meta</add>
<add source="common\pedbounds.xml">\data\pedbounds.xml</add>
</archive>
</content>
</package>"#;

    #[test]
    fn an_assembly_lists_metadata_and_install_targets()
    {
        let assembly = parse_oiv_assembly(ASSEMBLY);
        assert_eq!(assembly.name.as_deref(), Some("Realistic Euphoria Reactions"));
        assert_eq!(assembly.version.as_deref(), Some("1.1")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(assembly.author.as_deref(), Some("ChrisPy"));
        assert_eq!(assembly.targets.len(), SAMPLE_TARGET_COUNT);
        assert_eq!(assembly.targets[0].archive, "update/update.rpf");
        assert_eq!(assembly.targets[0].source, "tune/physicstasks.ymt");
        assert_eq!(
            assembly.targets[0].destination,
            "x64/data/tune/physicstasks.ymt"
        );
        assert_eq!(assembly.targets[THIRD_TARGET_INDEX].archive, "common.rpf");
        assert_eq!(assembly.targets[THIRD_TARGET_INDEX].destination, "data/pedbounds.xml");
    }

    #[test]
    fn a_loose_add_writes_a_bare_destination()
    {
        let assembly = parse_oiv_assembly(
            r#"<package><content><add source="QuantV.asi">QuantV.asi</add></content></package>"#,
        );
        assert_eq!(assembly.targets.len(), 1);
        assert_eq!(
            oiv_target_label(&assembly.targets[0].archive, &assembly.targets[0].destination),
            "QuantV.asi"
        );
        assert_eq!(
            oiv_target_label("update/update.rpf", "common/data/ai/weapons.meta"),
            "update/update.rpf::common/data/ai/weapons.meta"
        );
    }

    const NESTED_ARCHIVE_TARGETS: usize = 2;
    #[test]
    fn a_nested_archive_keeps_the_archive_it_sits_in()
    {
        // Base-game replacements nest one archive inside another. Opening
        // the inner one replaced the outer path and closing it forgot the
        // outer archive, so the inner target lost its `update/update.rpf`
        // prefix and the next add read as a loose game file.
        let assembly = parse_oiv_assembly(
            r#"<archive path="update\update.rpf"><archive path="x64\data\lang\americanrel.rpf"><add source="g">global.gxt2</add></archive><add source="h">common\data\handling.meta</add></archive>"#,
        );
        assert_eq!(assembly.targets.len(), NESTED_ARCHIVE_TARGETS);
        assert_eq!(
            oiv_target_label(&assembly.targets[0].archive, &assembly.targets[0].destination),
            "update/update.rpf/x64/data/lang/americanrel.rpf::global.gxt2"
        );
        assert_eq!(
            oiv_target_label(&assembly.targets[1].archive, &assembly.targets[1].destination),
            "update/update.rpf::common/data/handling.meta"
        );
    }

    #[test]
    fn a_self_closing_add_needs_no_destination()
    {
        let assembly = parse_oiv_assembly(
            r#"<archive path="common.rpf"><add source="x.meta"/></archive>"#,
        );
        assert!(assembly.targets.is_empty());
    }

    #[test]
    fn entities_are_decoded_in_paths_and_metadata()
    {
        let assembly = parse_oiv_assembly(
            r#"<package><metadata><name>Tom &amp; Jerry</name></metadata><content><add source="sounds\Drum &amp; Bass\hit.wav">\data\Drum &amp; Bass\hit.wav</add></content></package>"#,
        );
        assert_eq!(assembly.name.as_deref(), Some("Tom & Jerry"));
        assert_eq!(assembly.targets.len(), 1);
        assert_eq!(assembly.targets[0].source, "sounds/Drum & Bass/hit.wav");
        assert_eq!(
            assembly.targets[0].destination,
            "data/Drum & Bass/hit.wav"
        );
    }
}
