//! Package layouts the detector recognizes (loader mirrors, path-streaming nodes), reported as insights.

use super::{PackageReport, ReadmeInsight, build_readme_insight, ReadmeInsightKind, ReadmeInsightText, ReadmeInsightMeta, LANGUAGE_PACK_MAX_CONFIDENCE, Component, normalize_path, file_name};

pub(in crate::planning::analysis) fn add_layout_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for layout in detected_layout_templates(report)
    {
        let insight = readme_insight!(
            ReadmeInsightKind::Layout,
            "layout template".to_string(),
            layout,
            ReadmeInsightMeta {
                source_readme: "package layout",
                line_number: 0,
                evidence: "",
                confidence: LANGUAGE_PACK_MAX_CONFIDENCE,
                rule_id: "layout.template",
            },
        );
        insights.push(insight);
    }
}

pub(in crate::planning::analysis) fn detected_layout_templates(report: &PackageReport) -> Vec<String>
{
    let mut layouts = Vec::new();
    let has = |component| report.component_paths.contains(&component);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if has(Component::ModLoaderContent)
        && (has(Component::Data)
            || has(Component::Models)
            || has(Component::Text)
            || has(Component::Anim)
            || has(Component::Audio))
    {
        layouts.push(
            "modloader mirror: package has game-folder structure suitable for modloader"
                .to_string(),
        );
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if has(Component::Cleo) || has(Component::CleoText) || has(Component::CleoPlugin)
    {
        layouts.push("CLEO package: .cs/.cs4/.cs3 → CLEO/, .cleo plugins → CLEO/cleo_plugins/, .fxt → CLEO/cleo_text/".to_string());
    }
    if has(Component::Asi)
    {
        layouts.push("ASI root package: .asi/.dll/.ini payload likely belongs in the game root or ASI-supported modloader folder".to_string());
    }
    if has(Component::ImgReplacement)
    {
        layouts.push("gta3.img payload: loose .dff/.txd/.col files should be isolated under modloader/<mod>/gta3.img".to_string());
    }
    if has(Component::Text)
    {
        layouts
            .push("language/text package: .gxt or text assets map to the text folder".to_string());
    }
    if report.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        path.contains("/data/")
            || path.contains("/models/")
            || path.contains("/text/")
            || path.contains("/anim/")
            || path.contains("/audio/")
    })
    {
        layouts.push("root mirror: archive contains direct game-folder names".to_string());
    }
    // std.stream layout requirements ModLoader enforces by folder name.
    if report
        .entries
        .iter()
        .any(|entry| is_streaming_nodes(&normalize_path(&entry.path)))
    {
        layouts.push("streaming nodes: nodesN.dat load only inside an *.img folder — place under modloader/<mod>/gta3.img/".to_string());
    }
    if report.entries.iter().any(|entry| {
        let lower = normalize_path(&entry.path).to_ascii_lowercase();
        lower
            .split('/')
            .any(|seg| seg == "player.img" || seg == "player_img")
    })
    {
        layouts.push("clothing: new clothes must sit in a folder named player.img — modloader/<mod>/player.img/".to_string());
    }
    layouts.sort();
    layouts.dedup();
    return layouts;
}

/// A `nodes<N>.dat` path-streaming file (nodes0.dat … nodes63.dat), which
/// ModLoader's std.stream only loads from inside an `*.img` folder.
pub(in crate::planning::analysis) fn is_streaming_nodes(path: &str) -> bool
{
    let name = file_name(&path.to_ascii_lowercase()).to_string();
    let Some(stem) = name.strip_suffix(".dat") else {
        return false;
    };
    let Some(digits) = stem.strip_prefix("nodes") else {
        return false;
    };
    return !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit());
}
