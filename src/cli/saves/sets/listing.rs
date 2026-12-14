//! `saves set providers|list|show`: the capture providers, the save sets and one set's revisions.

use super::{SaveSetCommandOptions, AppError, capture_provider_descriptors, print_json_report, list_save_sets, OutputMode, read_save_set_index, human_bytes};

/// One `saves set providers` invocation.
pub(in crate::cli) fn save_set_providers(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let json = options.json;

            let providers = capture_provider_descriptors();
            if json
            {
                print_json_report(&providers)?;
                return Ok(());
            }
            for provider in providers
            {
                let mut capabilities = Vec::new();
                if provider.file_state
                {
                    capabilities.push("file state");
                }
                if provider.transient_state
                {
                    capabilities.push("transient state");
                }
                if provider.machine_state
                {
                    capabilities.push("machine state");
                }
                if provider.restore
                {
                    capabilities.push("restorable");
                }
                println!(
                    "{:<10} {} [{}] — {}",
                    provider.kind,
                    provider.display,
                    capabilities.join(", "),
                    provider.notes
                );
            }
            return Ok(());

}

/// One `saves set list` invocation.
pub(in crate::cli) fn save_set_list(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _description = options.description;
    let _revision = options.revision;
    let game_root = options.game_root;
    let json = options.json;

            let sets = list_save_sets(&game_root)?;
            if json
            {
                print_json_report(&sets)?;
                return Ok(());
            }
            if sets.is_empty()
            {
                println!("(no save sets)");
            }
            for set in sets
            {
                println!(
                    "{}: {} revision(s), active {}{}",
                    set.name,
                    set.revisions,
                    set.active.as_deref().unwrap_or("(none)"),
                    set.description
                        .as_deref()
                        .map(|description| format!(" — {description}"))
                        .unwrap_or_default()
                );
            }
            return Ok(());

}

/// Print one save set's revisions, as JSON or as the human report.
pub(in crate::cli) fn show_save_set(game_root: &std::path::Path, name: &str, json: OutputMode) -> Result<(), AppError>
{
    let index = read_save_set_index(game_root, name)?;
    if json.is_json()
    {
        print_json_report(&index)?;
        return Ok(());
    }
    println!("save set: {}", index.name);
    println!("active: {}", index.active.as_deref().unwrap_or("(none)"));
    for revision in &index.revisions
    {
        let provider = revision
            .capture_provider
            .as_deref()
            .filter(|provider| *provider != "save-file")
            .map(|provider| {
                format!(
                    " via {provider}{}",
                    revision
                        .capture_format
                        .as_deref()
                        .map(|format| format!(" ({format})"))
                        .unwrap_or_default()
                )
            })
            .unwrap_or_default();
        println!(
            "  {} {} [{}] {} file(s) {}{}{}{}{}",
            revision.id,
            revision.reason,
            revision.source,
            revision.file_count,
            human_bytes(revision.total_bytes),
            revision
                .label
                .as_deref()
                .map(|label| format!(" — {label}"))
                .unwrap_or_default(),
            if revision.tags.is_empty()
            {
                String::new()
            }
            else
            {
                format!(" [{}]", revision.tags.join(", "))
            },
            provider,
            revision
                .parent
                .as_deref()
                .map(|parent| format!(" parent {parent}"))
                .unwrap_or_default()
        );
        if !revision.linked_artifacts.is_empty()
        {
            println!(
                "    artifacts: {}",
                revision
                    .linked_artifacts
                    .iter()
                    .map(|artifact| format!("{} ({})", artifact.provider, artifact.sha256))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        if let Some(metadata) = &revision.save_metadata
        {
            println!(
                "    save: {}{}{}{}",
                metadata
                    .name
                    .as_deref()
                    .map(|name| format!("{name}, "))
                    .unwrap_or_default(),
                metadata
                    .money
                    .map(|money| format!("${money}, "))
                    .unwrap_or_default(),
                metadata
                    .missions
                    .map(|missions| format!("{missions} mission(s)"))
                    .unwrap_or_default(),
                if metadata.checksum_ok {
                    ""
                } else {
                    " (checksum mismatch)"
                }
            );
        }
    }
    return Ok(());
}
