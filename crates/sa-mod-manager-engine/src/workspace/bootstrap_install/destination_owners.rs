//! Which recorded bootstrap install owns each game file, keyed by a case-folded path.

use crate::prelude::BTreeMap;
use crate::prelude::Path;
use crate::prelude::fs;
use super::BootstrapManifest;

/// The mod id owning each destination recorded by another bootstrap install.
/// Comparing case-folded paths prevents two providers from silently trading a
/// runtime file; the user must uninstall the recorded provider first.
pub(super) fn recorded_destination_owners(state: &Path) -> BTreeMap<String, String>
{
    let folder = state.join("bootstrap-installs");
    let Ok(entries) = fs::read_dir(&folder) else
    {
        return BTreeMap::new();
    };
    let mut owners = BTreeMap::new();
    for entry in entries.flatten()
    {
        let Ok(text) = fs::read_to_string(entry.path()) else
        {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<BootstrapManifest>(&text) else
        {
            continue;
        };
        for file in &manifest.files
        {
            owners.insert(
                normalized_path(Path::new(&file.destination)),
                manifest.mod_id.clone(),
            );
        }
    }
    return owners;
}

pub(super) fn normalized_path(path: &Path) -> String
{
    return path
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
}
