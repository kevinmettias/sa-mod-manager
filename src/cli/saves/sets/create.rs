//! `saves set create`: a new save set from the live save roots.

use super::{SaveSetCommandOptions, AppError, usage_error, save_roots_for_command, save_root_sources, NewSaveSetSource, create_save_set, print_json_report};

/// One `saves set create` invocation.
pub(in crate::cli) fn save_set_create(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let save_roots = options.save_roots;
    let description = options.description;
    let from_set = options.from_set;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let from_live = options.from_live;
    let empty = options.empty;

            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set create needs a name"))?;
            if positional.len() > 1
            {
                return Err(usage_error("saves set create takes one name"));
            }
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if from_live && (from_set.is_some() || empty)
            {
                return Err(usage_error(
                    "--from-live cannot be combined with --from-set or --empty",
                ));
            }
            let (roots, _adapter, _profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let source = if let Some(set) = from_set.as_deref()
            {
                NewSaveSetSource::FromSet {
                    set,
                    revision: options.revision.clone(),
                }
            }
            else if empty
            {
                NewSaveSetSource::Empty(&sources)
            }
            else
            {
                NewSaveSetSource::Live(&sources)
            };
            let created =
                create_save_set(&game_root, name, description.as_deref(), source)?;
            if json
            {
                print_json_report(&created)?;
                return Ok(());
            }
            println!(
                "created save set {} ({} revision(s))",
                created.name, created.revisions
            );
            return Ok(());

}
