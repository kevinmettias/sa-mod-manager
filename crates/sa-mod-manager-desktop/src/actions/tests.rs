//! Tests of the UI actions, by topic, and the fixtures the topic files share.

use crate::prelude::FixtureValue;

mod pending_runs;
mod native_launch;
mod managed_launch;
mod failed_saves;
mod readme_proposals;
mod renewed_names;
mod install_roots;
mod doctor_fixes;
mod profile_lifecycle;
mod mod_versions;
mod content_index;
mod typed_folder;

/// A finished (stale) UI run: its journal records one materialized file.
struct StaleUiRun
{
    journal: PathBuf,
    materialized: PathBuf,
}

use super::launch::remember_pending_run;
use crate::prelude::*;

fn test_preferences() -> crate::preferences::UiPreferences
{
    return crate::preferences::UiPreferences::default();
}

fn stale_ui_run(game_root: &Path, name: &str) -> StaleUiRun
{
    let journal = game_root.join(".sa-mod-manager").join("journals").join(name);
    let materialized = game_root.join("CLEO").join(format!("{name}.cs"));
    fs::create_dir_all(journal.parent().fixture("parent")).fixture("create fixture");
    fs::create_dir_all(materialized.parent().fixture("parent")).fixture("create fixture");
    fs::write(&materialized, "script").fixture("write fixture");
    fs::write(
        &journal,
        format!(
            "version=1\nmode=ephemeral-run\nnew={}\n",
            escape_value(&materialized.display().to_string())
        ),
    )
    .fixture("write fixture");
    remember_pending_run(game_root, &journal, Some(u32::MAX)).fixture("remember the run");
    return StaleUiRun { journal, materialized };
}

fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
    return root;
}

fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}
