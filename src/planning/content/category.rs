//! The San Andreas content categories and how a materialized target is sorted into one.

use super::{is_cleo_script, is_cleo_plugin};
use crate::prelude::Component;

pub(super) const CONTENT_CATEGORY_COUNT: usize = 11;

/// The San-Andreas-native content buckets a materialized file can fall into.
/// These are the "viewers" the UI groups by: the loader subsystems (ModLoader,
/// CLEO, ASI) plus the direct game resources modders replace.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum ContentCategory
{
    ModLoader,
    Cleo,
    Asi,
    Img,
    Models,
    Text,
    Anim,
    Audio,
    Data,
    Script,
    Other,
}

impl ContentCategory
{
    /// Every category in a stable display order, so the UI can render a fixed
    /// set of tabs/filters without discovering them from the data.
    pub(crate) fn all() -> [ContentCategory; CONTENT_CATEGORY_COUNT]
    {
        return [
            ContentCategory::ModLoader,
            ContentCategory::Cleo,
            ContentCategory::Asi,
            ContentCategory::Img,
            ContentCategory::Models,
            ContentCategory::Text,
            ContentCategory::Anim,
            ContentCategory::Audio,
            ContentCategory::Data,
            ContentCategory::Script,
            ContentCategory::Other,
        ];
    }

    pub(crate) fn label(self) -> &'static str
    {
        return match self
        {
            ContentCategory::ModLoader => "ModLoader",
            ContentCategory::Cleo => "CLEO",
            ContentCategory::Asi => "ASI",
            ContentCategory::Img => "IMG / DFF / TXD",
            ContentCategory::Models => "Models",
            ContentCategory::Text => "Text / GXT",
            ContentCategory::Anim => "Animation",
            ContentCategory::Audio => "Audio",
            ContentCategory::Data => "Data",
            ContentCategory::Script => "Scripts",
            ContentCategory::Other => "Other",
        };
    }

    /// One line describing what this subsystem's viewer shows, so each category
    /// reads as its own tailored viewer rather than a generic file list.
    pub(crate) fn description(self) -> &'static str
    {
        return match self
        {
            ContentCategory::ModLoader =>
            {
                "ModLoader sandboxes each mod in its own modloader/<name> folder, so these rarely \
                 collide — grouped by mod folder below."
        }
            ContentCategory::Cleo =>
            {
                "CLEO scripts (.cs CLEO5, .cs4/.cs3 compat), plugins (.cleo → cleo_plugins), \
                 modules (→ cleo_modules), text (.fxt → cleo_text). Two scripts with the same file \
                 name are the usual conflict."
    }
            ContentCategory::Asi =>
            {
                "ASI plugins load through an ASI loader (e.g. Ultimate ASI Loader). Duplicate .asi \
                 names or clashing loader DLLs are the thing to watch."
    }
            ContentCategory::Img =>
            {
                "Loose DFF/TXD models and IMG archives. Same-named entries: the winning mod's \
                 version is what the game streams."
}
            ContentCategory::Models => "Model files. Later mods overwrite same-named models.",
            ContentCategory::Text =>
            {
                "GXT text tables. Replacing a whole GXT usually wins over partial edits."
            }
            ContentCategory::Anim => "Animation files (.ifp). Same-named packs overwrite.",
            ContentCategory::Audio => "Audio streams and SFX packs.",
            ContentCategory::Data =>
            {
                "Direct data files (handling.cfg, gta.dat, *.ide, *.ipl). The most conflict-prone \
                 category — merges are often needed here."
            }
            ContentCategory::Script => "Mission/script files (main.scm).",
            ContentCategory::Other => "Files that did not match a known San Andreas category.",
        };
    }

    /// A compact chip label for the per-mod flags column, where space is tight.
    pub(crate) fn short_label(self) -> &'static str
    {
        return match self
        {
            ContentCategory::ModLoader => "ML",
            ContentCategory::Cleo => "CS",
            ContentCategory::Asi => "ASI",
            ContentCategory::Img => "IMG",
            ContentCategory::Models => "MDL",
            ContentCategory::Text => "GXT",
            ContentCategory::Anim => "ANM",
            ContentCategory::Audio => "AUD",
            ContentCategory::Data => "DAT",
            ContentCategory::Script => "SCM",
            ContentCategory::Other => "•",
        };
    }
}

pub(super) fn categorize_content_target(target: ContentCategoryTarget<'_>) -> ContentCategory
{
    let kind = target.kind;
    let target_lower = target.target_lower;
    let lower = target_lower.to_ascii_lowercase();
    // Anything inside a `modloader/<mod>` sandbox is ModLoader content — including
    // `.asi`/`.cleo`/`.cs`, which ModLoader's std.asi loads straight from the mod
    // folder — so a self-contained mod stays grouped under its sandbox in the
    // viewer instead of scattering into the CLEO/ASI tabs.
    if lower
        .split('/')
        .any(crate::constants::is_modloader_folder_word)
    {
        return ContentCategory::ModLoader;
    }
    return match kind.to_ascii_lowercase().as_str()
    {
        "modloader" => ContentCategory::ModLoader,
        "cleo" | "cleo_text" | "cleo_plugin" | "cleo_plugins" | "cleo_modules" | "cleo_saves" => {
            ContentCategory::Cleo
    }
        "asi" | "plugin" => ContentCategory::Asi,
        _ => categorize_by_path(&lower),
    };
}

/// Sort a materialized file into a viewer bucket. The install root's `kind` wins
/// for loader subsystems (that is the modder's own declaration); direct/managed
/// roots are classified by the target path so `data/`, `models/`, `.gxt`, etc.
/// land in the right resource viewer.
pub(super) struct ContentCategoryTarget<'a>
{
    pub(super) kind: &'a str,
    pub(super) target_lower: &'a str,
}

pub(super) fn categorize_by_path(lower: &str) -> ContentCategory
{
    return if crate::parsing::component_rule_matches(lower, &Component::ASI)
    {
        ContentCategory::Asi
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    else if is_cleo_script(lower)
        || is_cleo_plugin(lower)
        || crate::parsing::component_rule_matches(lower, &Component::CLEO_TEXT)
    {
        // CLEO scripts (.cs/.cs4/.cs3), plugins (.cleo) and text (.fxt) all belong
        // to the CLEO subsystem viewer.
        ContentCategory::Cleo
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    else if lower.ends_with(".img") || lower.ends_with(".dff") || lower.ends_with(".txd")
    {
        ContentCategory::Img
    }
    else if lower.ends_with(".gxt") || has_segment_needle(SegmentNeedle { lower, needle: "text" })
    {
        ContentCategory::Text
    }
    else if lower.ends_with(".ifp") || has_segment_needle(SegmentNeedle { lower, needle: "anim" })
    {
        ContentCategory::Anim
    }
    else if has_segment_needle(SegmentNeedle { lower, needle: "audio" }) || lower.ends_with(".ogg")
    {
        ContentCategory::Audio
    }
    else if has_segment_needle(SegmentNeedle { lower, needle: "models" })
    {
        ContentCategory::Models
    }
    else if lower.ends_with(".scm") || lower.ends_with(".cm")
    {
        ContentCategory::Script
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    } else if has_segment_needle(SegmentNeedle { lower, needle: "data" })
        || lower.ends_with(".dat")
        || lower.ends_with(".ide")
        || lower.ends_with(".ipl")
        || lower.ends_with(".cfg")
    {
        ContentCategory::Data
    }
    else
    {
        ContentCategory::Other
    };
}

/// True when `needle` appears as a whole path segment (bounded by `/`), so
/// `data/handling.cfg` matches "data" but `metadata.dat` does not.
pub(super) struct SegmentNeedle<'a>
{
    pub(super) lower: &'a str,
    pub(super) needle: &'a str,
}

pub(super) fn has_segment_needle(segment: SegmentNeedle<'_>) -> bool
{
    let lower = segment.lower;
    let needle = segment.needle;
    return lower.split('/').any(|segment| segment == needle);
}
