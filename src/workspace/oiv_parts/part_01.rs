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
