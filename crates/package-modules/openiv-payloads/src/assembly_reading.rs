//! Interpreting assembly.xml elements as package metadata and the install target each `<add>` declares.

use crate::InstallTarget;
use crate::markup::{Node, Tag, attribute, nodes};
use sa_mod_manager_wasm_codec_guest::request::text as request_text;
use serde_json::{Value, json};

const PATH_SEPARATOR: char = '\\';

pub(crate) struct Assembly
{
    pub(crate) name: Option<String>,
    pub(crate) version: Option<String>,
    pub(crate) author: Option<String>,
    pub(crate) targets: Vec<InstallTarget>,
}

#[derive(Default)]
struct Inside
{
    name: bool,
    author: bool,
    major: bool,
    minor: bool,
}

struct AssemblyState
{
    name: Option<String>,
    author: Option<String>,
    major: Option<String>,
    minor: Option<String>,
    /// The `<archive>` elements open at this point, outermost first: an
    /// inner archive lives inside the outer one, so its path continues it.
    archives: Vec<String>,
    add_source: Option<String>,
    inside: Inside,
    targets: Vec<InstallTarget>,
}

/// Answer `read`: the metadata and targets of the `manifest` text.
pub(crate) fn handle(request: &Value) -> Value
{
    let assembly = parse_assembly(request_text(request, "manifest"));
    let targets: Vec<Value> = assembly
        .targets
        .iter()
        .map(|target| {
            return json!({
                "archive": target.archive,
                "destination": target.destination,
                "source": target.source,
            });
        })
        .collect();
    return json!({
        "name": assembly.name,
        "version": assembly.version,
        "author": assembly.author,
        "targets": targets,
    });
}

pub(crate) fn parse_assembly(text: &str) -> Assembly
{
    let mut state = AssemblyState {
        name: None,
        author: None,
        major: None,
        minor: None,
        archives: Vec::new(),
        add_source: None,
        inside: Inside::default(),
        targets: Vec::new(),
    };
    for node in nodes(text)
    {
        match node
        {
            Node::Tag(tag) => apply_tag(&mut state, &tag),
            Node::Text(value) => apply_text(&mut state, &value),
        }
    }
    let version = match (state.major, state.minor)
    {
        (Some(major), Some(minor)) => Some(format!("{major}.{minor}")),
        (Some(major), None) => Some(major),
        _ => None,
    };
    return Assembly {
        name: state.name,
        version,
        author: state.author,
        targets: state.targets,
    };
}

fn apply_tag(state: &mut AssemblyState, tag: &Tag)
{
    match (tag.name.as_str(), tag.closing)
    {
        ("archive", false) =>
        {
            let path = attribute(&tag.attributes, "path")
                .map(|path| normalize_path(&path))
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
                attribute(&tag.attributes, "source").map(|source| normalize_path(&source))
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

fn apply_text(state: &mut AssemblyState, value: &str)
{
    let value = value.trim();
    if value.is_empty()
    {
        return;
    }
    if let Some(source) = state.add_source.take()
    {
        state.targets.push(InstallTarget {
            archive: state
                .archives
                .iter()
                .filter(|path| !path.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join("/"),
            destination: normalize_path(value),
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

fn normalize_path(value: &str) -> String
{
    let normalized = value.replace(PATH_SEPARATOR, "/");
    return normalized.trim_start_matches('/').to_string();
}
