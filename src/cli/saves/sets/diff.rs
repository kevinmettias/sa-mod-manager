//! `saves set diff`: the differences between two revisions.

use super::{SaveSetCommandOptions, AppError, THREE_ARGUMENTS, usage_error, THIRD_ARGUMENT_INDEX, read_save_set_index, diff_save_revisions, print_json_report};

/// One `saves set diff` invocation.
pub(in crate::cli) fn save_set_diff(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            let usage = || usage_error("saves set diff needs <set> <revision> [revision]");
            if positional.len() > THREE_ARGUMENTS
            {
                return Err(usage());
            }
            let [name, from, ..] = positional.as_slice()
            else
            {
                return Err(usage());
            };
            let to = if let Some(to) = positional.get(THIRD_ARGUMENT_INDEX)
            {
                to.clone()
            }
            else
            {
                read_save_set_index(&game_root, name)?
                    .active
                    .ok_or_else(|| usage_error("the set has no active revision to compare with"))?
            };
            let diff = diff_save_revisions(&game_root, name, from, &to)?;
            if json
            {
                print_json_report(&diff)?;
                return Ok(());
            }
            println!("diff {}: {} -> {}", diff.save_set, diff.from, diff.to);
            if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
            {
                let field = |label: &str, left: String, right: String| {
                    if left != right
                    {
                        println!("  {label}: {left} -> {right}");
                    }
                };
                field(
                    "money",
                    before
                        .money
                        .map(|money| format!("${money}"))
                        .unwrap_or_else(|| "?".to_string()),
                    after
                        .money
                        .map(|money| format!("${money}"))
                        .unwrap_or_else(|| "?".to_string()),
                );
                field(
                    "missions",
                    before
                        .missions
                        .map(|missions| missions.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    after
                        .missions
                        .map(|missions| missions.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                );
            }
            for root in &diff.roots
            {
                println!(
                    "  root {}: +{} -{} ~{} ={}",
                    root.label,
                    root.added.len(),
                    root.removed.len(),
                    root.changed.len(),
                    root.unchanged
                );
                for file in &root.added
                {
                    println!("    + {}", file.path);
                }
                for file in &root.removed
                {
                    println!("    - {}", file.path);
                }
                for change in &root.changed
                {
                    println!(
                        "    ~ {} ({} -> {} bytes)",
                        change.path, change.from_bytes, change.to_bytes
                    );
                }
            }
            return Ok(());

}
