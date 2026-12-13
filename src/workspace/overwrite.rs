// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// ModLoader / CLEO internals and loader stubs that live in these folders but are
/// not "unmanaged content" — they belong to the loaders themselves.
const INFRASTRUCTURE_FILES: [&str; 6] = [
    "modloader.ini",
    "modloader.log",
    "modloader.asi",
    "cleo.asi",
    "cleo.log",
    "cleo.ini",
];

/// Files sitting in the game folder's mod areas (`modloader/`, `cleo/`) that no
/// enabled mod in the current profile provides — MO2's "overwrite": content
/// installed by hand or left behind by a tool, which the manager does not touch.
///
/// `owned` is the set of materialized target paths from the content index
/// (forward-slash, relative to the game root). Only `modloader/` and `cleo/` are
/// scanned because they do not exist in a vanilla install, so anything there that
/// is neither owned nor loader infrastructure is genuinely unmanaged; `data/` and
/// friends are skipped since they mix with vanilla files.
pub(crate) fn collect_overwrite_files(game_root: &Path, owned: &BTreeSet<String>) -> Vec<String>
{
    // The game folder is case-insensitive: an owned target and the file on
    // disk are one file whatever their spelling.
    let owned: BTreeSet<String> = owned.iter().map(|target| target.to_lowercase()).collect();
    let mut result = Vec::new();
    for folder in ["modloader", "cleo"]
    {
        let root = game_root.join(folder);
        if !root.is_dir()
        {
            continue;
        }
        let Ok(files) = collect_files_recursive(&root) else {
            continue;
        };
        for file in files
        {
            let Ok(relative) = file.strip_prefix(game_root) else {
                continue;
            };
            let relative = relative.to_string_lossy().replace('\\', "/");
            // ModLoader/CLEO keep internals in dot-folders (.data, .profiles); skip.
            if relative.split('/').any(|segment| segment.starts_with('.'))
            {
                continue;
            }
            let base = relative
                .rsplit('/')
                .next()
                .unwrap_or(&relative)
                .to_ascii_lowercase();
            if INFRASTRUCTURE_FILES.contains(&base.as_str())
            {
                continue;
            }
            if owned.contains(&relative.to_lowercase())
            {
                continue;
            }
            result.push(relative);
        }
    }
    result.sort();
    result.dedup();
    return result;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn overwrite_lists_unmanaged_and_skips_owned_and_infra()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-overwrite-{}-{}",
            std::process::id(),
            unix_now()
        ));
        // Unmanaged: present in modloader/ but not owned.
        write_file(
            &root.join("modloader").join("HandInstalled").join("left.dff"),
            "x",
        );
        // Owned by an enabled mod → excluded.
        write_file(&root.join("modloader").join("FromMod").join("right.dff"), "x");
        // Loader internals / infrastructure → excluded.
        write_file(&root.join("modloader").join(".data").join("cache"), "x");
        write_file(&root.join("modloader").join("modloader.log"), "x");

        let mut owned = BTreeSet::new();
        owned.insert("modloader/FromMod/right.dff".to_string());

        let result = collect_overwrite_files(&root, &owned);
        assert_eq!(result, vec!["modloader/HandInstalled/left.dff".to_string()]);
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_owned_file_in_a_differently_cased_folder_is_not_unmanaged()
    {
        // A mod configured for `modloader/SkyGfx` lands in an existing
        // `modloader/skygfx` folder: one folder on NTFS. Its files were
        // compared by spelling and listed as hand-installed content.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-overwrite-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        write_file(&root.join("modloader").join("skygfx").join("Shader.fx"), "x");
        let mut owned = BTreeSet::new();
        owned.insert("modloader/SkyGfx/shader.fx".to_string());

        let result = collect_overwrite_files(&root, &owned);

        assert!(result.is_empty(), "{result:?}");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn write_file(path: &Path, contents: &str)
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent)
                .expect("the test fixture is created before this assertion reads it");
        }
        fs::write(path, contents)
            .expect("the test fixture is created before this assertion reads it");
    }
}
