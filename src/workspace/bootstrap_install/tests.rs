//! Bootstrap install tests: the shared game-folder fixture, with the cases grouped by the behavior they exercise.

use super::*;
use crate::prelude::DryRun;
use crate::prelude::FixtureValue;
use crate::prelude::PathBuf;
use crate::prelude::fs;
use crate::prelude::state_directory;
use crate::prelude::unix_now;
use std::env;

mod round_trips;
mod read_only_files;
mod protected_files;
mod destination_conflicts;
mod uninstall_refusals;
mod interrupted_runs;
mod rollback;
mod status;

/// Fixture paths handed back by `fixture`.
struct BootstrapFixture
{
    root: PathBuf,
    source: PathBuf,
}

fn test_fixture(name: &str) -> BootstrapFixture
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-install-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("source")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let source = root.join("source");
    let state = state_directory(&root);
    fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
    fs::write(
        state.join("mods").join("m").join("mod.json"),
        format!(
            r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    return BootstrapFixture { root, source };
}
