//! `saves set import`: import a save folder as a revision.

use super::{SaveSetCommandOptions, AppError, TWO_ARGUMENTS, usage_error, import_save_revision, ImportSaveRevision, print_json_report};

/// One `saves set import` invocation.
pub(in crate::cli) fn save_set_import(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let label_text = options.label_text;
    let tags = options.tags;
    let capture_provider = options.capture_provider;
    let capture_format = options.capture_format;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let reason = options.reason;
    let clear = options.clear;

            let Some([save_set, snapshot]) = positional.as_array::<TWO_ARGUMENTS>()
            else
            {
                return Err(usage_error(
                    "saves set import needs <set> <snapshot-directory>",
                ));
            };
            let source = std::path::PathBuf::from(snapshot);
            let imported = import_save_revision(ImportSaveRevision {
                game_root: &game_root,
                save_set,
                source_root: &source,
                reason: &reason,
                source_label: "import",
                label: label_text.as_deref(),
                tags: &tags,
                provider: capture_provider.as_deref(),
                format: capture_format.as_deref(),
                make_active: !clear,
            })?;
            if json
            {
                print_json_report(&imported)?;
                return Ok(());
            }
            println!(
                "imported {} into {} ({} file(s)){}{}",
                imported.id,
                save_set,
                imported.file_count,
                imported
                    .label
                    .as_deref()
                    .map(|label| format!(" — {label}"))
                    .unwrap_or_default(),
                if imported.tags.is_empty()
                {
                    String::new()
                }
                else
                {
                    format!(" [{}]", imported.tags.join(", "))
                }
            );
            return Ok(());

}
