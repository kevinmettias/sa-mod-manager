//! The `[[provider_file]]` entries of `diagnostics.toml`: the runtime files a
//! game's doctor names when they are missing.

use super::optional_string_list;
use crate::prelude::*;

/// How many files one entry may name.
const MAX_ALTERNATIVES: usize = 16;

/// Each entry's `names`: files that do the same job, so an imported mod with
/// any of them answers for the entry. The host tells the package's doctor
/// which imported mods provide one.
pub(super) fn parse(path: &Path, root: &toml::Table) -> Result<Vec<Vec<String>>, String>
{
    let Some(value) = root.get("provider_file") else
    {
        return Ok(Vec::new());
    };
    let Some(entries) = value.as_array() else
    {
        return Err(format!("{} field `provider_file` must be [[provider_file]] entries", path.display()));
    };
    let mut provider_files: Vec<Vec<String>> = Vec::with_capacity(entries.len());
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a provider_file that is not a table", path.display()));
        };
        let names = optional_string_list(table, "names")?;
        if names.is_empty() || names.len() > MAX_ALTERNATIVES
        {
            return Err(format!(
                "{} provider_file needs between 1 and {MAX_ALTERNATIVES} `names`",
                path.display()
            ));
        }
        for name in &names
        {
            if !is_plain_file_name(name)
            {
                return Err(format!(
                    "{} provider_file name `{name}` must be a file name without a folder",
                    path.display()
                ));
            }
        }
        if provider_files.contains(&names)
        {
            return Err(format!(
                "{} provider_file `{}` is declared twice",
                path.display(),
                names.join(", ")
            ));
        }
        provider_files.push(names);
    }
    return Ok(provider_files);
}

/// Whether `name` is a file name alone, and none of the characters the hint
/// key joins names with.
fn is_plain_file_name(name: &str) -> bool
{
    return !name.is_empty()
        && name.trim() == name
        && !name.chars().any(|character| return character.is_control() || "/\\:|*?\"<>".contains(character))
        && !matches!(name, "." | "..");
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn parsed(text: &str) -> Result<Vec<Vec<String>>, String>
    {
        let root: toml::Table = toml::from_str(text).expect("the fixture is TOML");
        return parse(Path::new("diagnostics.toml"), &root);
    }

    #[test]
    fn each_entry_names_files_that_do_the_same_job()
    {
        let files = parsed("[[provider_file]]\nnames = [\"hook.dll\", \"proxy.dll\"]\n[[provider_file]]\nnames = [\"patch.dll\"]\n")
            .expect("the entries are accepted");
        assert_eq!(files, vec![vec!["hook.dll", "proxy.dll"], vec!["patch.dll"]]);
        assert_eq!(parsed("").expect("none are needed"), Vec::<Vec<String>>::new());
    }

    #[test]
    fn an_entry_the_host_could_not_look_up_is_refused()
    {
        for text in [
            "provider_file = \"hook.dll\"\n",
            "[[provider_file]]\nnames = []\n",
            "[[provider_file]]\nnames = [\"plugins/hook.dll\"]\n",
            "[[provider_file]]\nnames = [\"hook|proxy.dll\"]\n",
            "[[provider_file]]\nnames = [\"hook.dll\"]\n[[provider_file]]\nnames = [\"hook.dll\"]\n",
        ]
        {
            let reason = parsed(text).expect_err("the entry is refused");
            assert!(reason.contains("provider_file"), "{text}: {reason}");
        }
    }
}
