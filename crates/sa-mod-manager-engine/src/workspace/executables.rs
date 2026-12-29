// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the executable list under judgment is what this names.
#[cfg(test)]
const SAMPLE_COUNT: usize = 2;

/// A user-configured run target (MO2's "executables"): an external tool the
/// manager can launch directly — a map editor, IMG tool, CLEO debugger, or the
/// game with custom arguments. Stored globally for the install under
/// `.sa-mod-manager/executables.json`; the built-in "play current profile"
/// target is not stored here (it always exists in the UI).
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Executable
{
    pub name: String,
    /// Absolute path to the executable, kept as a string for direct UI editing.
    pub path: String,
    /// Raw argument string, split at launch: whitespace separates arguments
    /// and double quotes keep one with spaces together.
    pub args: String,
}

impl Executable
{
    /// The arguments as a launch-ready vector (see [`Executable::split_arguments`]).
    pub fn arg_list(&self) -> Vec<String>
    {
        return Self::split_arguments(&self.args);
    }

    /// The other way round: these arguments as somebody would type them. One with a
    /// space in it stands in double quotes.
    pub fn typed_arguments(arguments: &[String]) -> String
    {
        let typed = |argument: &String| {
            let needs_quotes = argument.is_empty() || argument.contains(char::is_whitespace);
            return if needs_quotes { format!("\"{argument}\"") } else { argument.clone() };
        };
        return arguments.iter().map(typed).collect::<Vec<_>>().join(" ");
    }

    /// Typed arguments as a launch-ready vector: split at whitespace, except
    /// inside double quotes, which group a path or name with spaces (games
    /// install under `Program Files`; `-mod "Real Skybox"`) into one argument
    /// and are themselves dropped. Backslashes are literal, as in Windows
    /// paths. Run targets and the Play tab's launch arguments read text alike.
    pub fn split_arguments(text: &str) -> Vec<String>
    {
        let mut arguments = Vec::new();
        let mut current = String::new();
        let mut quoted = false;
        let mut started = false;
        for character in text.chars()
        {
            if character == '"'
            {
                quoted = !quoted;
                started = true;
            }
            else if character.is_whitespace() && !quoted
            {
                if started
                {
                    arguments.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            else
            {
                current.push(character);
                started = true;
            }
        }
        if started
        {
            arguments.push(current);
        }
        return arguments;
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct ExecutablesFile
{
    version: u32,
    executables: Vec<Executable>,
}

/// Read the configured run targets, or an empty list when none are saved or the
/// file is unreadable — a missing tool list must never break the Play tab.
pub fn read_executables(state_root: &Path) -> Vec<Executable>
{
    let Ok(text) = read_capped(&executables_path(state_root), MAX_CONTROL_FILE_BYTES) else {
        return Vec::new();
    };
    return serde_json::from_str::<ExecutablesFile>(&text)
        .map(|file| file.executables)
        .unwrap_or_default();
}

/// Persist the run targets under the manager state directory.
pub fn write_executables(
    state_root: &Path,
    executables: &[Executable],
) -> Result<(), AppError>
{
    if let Some(game_root) = state_root.parent()
    {
        before_game_state_write(game_root, "executables", StateWriteKind::Routine)?;
    }
    crate::reporting::ensure_store_replaceable::<ExecutablesFile>(
        &executables_path(state_root),
        MAX_CONTROL_FILE_BYTES,
        "run targets",
    )?;
    fs::create_dir_all(state_root)
        .with_context(|| format!("create state directory {}", state_root.display()))?;
    let file = ExecutablesFile {
        version: 1,
        executables: executables.to_vec(),
    };
    let mut text = serde_json::to_string_pretty(&file)
        .map_err(|err| AppError::Usage(format!("serialize executables: {err}")))?;
    text.push('\n');
    let path = executables_path(state_root);
    write_text_atomic(&path, &text).with_context(|| format!("write executables {}", path.display()))?;
    return Ok(());
}

fn executables_path(state_root: &Path) -> PathBuf
{
    return state_root.join("executables.json");
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn executables_round_trip_through_disk()
    {
        let root = state_root("round_trip");
        let executables = vec![
            Executable {
                name: "Map editor".to_string(),
                path: "C:/tools/MapEditor.exe".to_string(),
                args: "--fast -x".to_string(),
            },
            Executable {
                name: "Windowed game".to_string(),
                path: "gta_sa.exe".to_string(),
                args: String::new(),
            },
        ];
        write_executables(&root, &executables)
            .expect("the test fixture is created before this assertion reads it");
        let read = read_executables(&root);

        assert_eq!(read.len(), SAMPLE_COUNT);
        let [editor, windowed, ..] = read.as_slice() else {
            panic!("expected two executables, got {}", read.len());
        };
        assert_eq!(editor.name, "Map editor");
        assert_eq!(editor.arg_list(), vec!["--fast", "-x"]);
        assert!(windowed.arg_list().is_empty());
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_quoted_argument_with_spaces_stays_one_argument()
    {
        // Games install under `C:\Program Files (x86)\...`, so a tool given
        // the game's IMG path needs it quoted. The arguments were split at
        // every space, quotes and all, and the tool received the path in
        // pieces.
        let tool = Executable {
            name: "IMG tool".to_string(),
            path: "C:/tools/img.exe".to_string(),
            args: r#"--open "C:\Program Files (x86)\Rockstar Games\GTA San Andreas\models\gta3.img" -q"#
                .to_string(),
        };

        assert_eq!(
            tool.arg_list(),
            vec![
                "--open".to_string(),
                r"C:\Program Files (x86)\Rockstar Games\GTA San Andreas\models\gta3.img".to_string(),
                "-q".to_string(),
            ]
        );
    }

    #[test]
    fn saving_run_targets_never_replaces_a_file_it_could_not_read()
    {
        // An unreadable run-target list reads as empty, so adding one tool
        // on the Play tab wrote just that one over every saved target.
        let root = state_root("unreadable");
        let path = executables_path(&root);
        let damaged = "{\"version\":1,\"executables\":[{\"name\":\"Keep\",\"path\":\"a.exe\"},]}";
        fs::write(&path, damaged).expect("the test fixture is created before this assertion reads it");

        let mut executables = read_executables(&root);
        executables.push(Executable {
            name: "New".to_string(),
            path: "b.exe".to_string(),
            args: String::new(),
        });
        let saved = write_executables(&root, &executables);

        assert!(saved.is_err(), "the save is refused, not written over the file");
        assert_eq!(
            fs::read_to_string(&path).expect("the test fixture is created before this assertion reads it"),
            damaged
        );
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn missing_file_reads_as_empty()
    {
        let root = state_root("missing");
        assert!(read_executables(&root).is_empty());
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    fn state_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-exe-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root)
                .expect("the test fixture is created before this assertion reads it");
        }
        fs::create_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
        return root;
    }
}
