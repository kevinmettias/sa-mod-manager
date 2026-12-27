//! Interpreting assembly.xml elements as package metadata and the install target each `<add>` declares.

use super::{OivInstallTarget, oiv_nodes, OivNode, OivTag, oiv_attribute};

pub(super) const OIV_PATH_SEPARATOR: char = '\\';

pub(super) struct OivAssembly
{
    pub(super) name: Option<String>,
    pub(super) version: Option<String>,
    pub(super) author: Option<String>,
    pub(super) targets: Vec<OivInstallTarget>,
}

#[derive(Default)]
pub(super) struct OivInside
{
    pub(super) name: bool,
    pub(super) author: bool,
    pub(super) major: bool,
    pub(super) minor: bool,
}

pub(super) struct OivAssemblyState
{
    pub(super) name: Option<String>,
    pub(super) author: Option<String>,
    pub(super) major: Option<String>,
    pub(super) minor: Option<String>,
    /// The `<archive>` elements open at this point, outermost first: an
    /// inner archive lives inside the outer one, so its path continues it.
    pub(super) archives: Vec<String>,
    pub(super) add_source: Option<String>,
    pub(super) inside: OivInside,
    pub(super) targets: Vec<OivInstallTarget>,
}

pub(super) fn parse_oiv_assembly(text: &str) -> OivAssembly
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

pub(super) fn apply_oiv_tag(state: &mut OivAssemblyState, tag: &OivTag)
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

pub(super) fn apply_oiv_text(state: &mut OivAssemblyState, value: &str)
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

pub(super) fn normalize_oiv_path(value: &str) -> String
{
    let normalized = value.replace(OIV_PATH_SEPARATOR, "/");
    return normalized.trim_start_matches('/').to_string();
}
