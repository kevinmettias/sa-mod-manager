// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Files sitting in the game folder's package-declared runtime areas that no
/// enabled mod in the current profile provides — MO2's "overwrite": content
/// installed by hand or left behind by a tool, which the manager does not touch.
///
/// `owned` is the set of materialized target paths from the content index
/// (forward-slash, relative to the game root). Runtime folders and their
/// infrastructure files come from the loaded package's infrastructure data.
pub(crate) fn collect_overwrite_files(game_root: &Path, owned: &BTreeSet<String>) -> Vec<String>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.infrastructure_spec() else
    {
        return Vec::new();
    };
    let owned: BTreeSet<String> = owned.iter().map(|target| target.to_lowercase()).collect();
    let mut folders: Vec<String> = Vec::new();
    let mut infrastructure_files: BTreeSet<String> = BTreeSet::new();
    for runtime in &spec.runtimes
    {
        if !folders.contains(&runtime.folder)
        {
            folders.push(runtime.folder.clone());
        }
        for file in &runtime.infrastructure_files
        {
            infrastructure_files.insert(file.to_ascii_lowercase());
        }
    }
    let mut result = Vec::new();
    for folder in folders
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
            // Runtime internals live in dot-folders (.data, .profiles); skip.
            if relative.split('/').any(|segment| segment.starts_with('.'))
            {
                continue;
            }
            let base = relative
                .rsplit('/')
                .next()
                .unwrap_or(&relative)
                .to_ascii_lowercase();
            if infrastructure_files.contains(&base)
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
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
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
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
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
