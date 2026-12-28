//! What a process of a game is, by the command line that Steam noted for it.
//! Steam counts all that its launch command starts as the game: with the launch
//! prompt in that command, this is also the prompt and the manager's window.
//! Only the kind goes further; no path and no command line does.

/// How the names of the manager's own programs begin.
const MANAGER: &str = "sa-mod-manager";

/// Below this folder of a library are the games.
const GAMES: &str = "/steamapps/common/";

/// The words with which the manager's own processes start a game.
const LAUNCHES: [&str; 4] = ["launch-active", "launch", "prepare-run", "--launch"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Program
{
    ManagerWindow,
    /// The manager at work to start the game.
    ManagerLaunch,
    /// The prompt, or something else the manager does.
    Manager,
    /// A program out of a folder of the games.
    FromTheLibrary,
    /// Steam could not read the command line: a protected or an elevated program.
    Unreadable,
    /// Something else: a launcher or a tool of the game, but also a browser that
    /// the manager's window opened.
    Other,
}

impl Program
{
    /// By the text behind `as a tracked process`, which is in quotes and has
    /// quotes in it.
    pub(super) fn of(command: &str) -> Self
    {
        let command = command.trim();
        let command = command.strip_prefix('"').and_then(|command| return command.strip_suffix('"')).unwrap_or(command);
        let command = command.trim().to_lowercase().replace('\\', "/");
        if command.is_empty()
        {
            return Self::Unreadable;
        }
        let (program, arguments) = program_and_arguments(&command);
        let name = program.rsplit('/').next().unwrap_or(program);
        if name.starts_with(MANAGER)
        {
            return of_the_manager(name, arguments);
        }
        // Windows starts an elevated program for another: what counts is that one.
        if name.starts_with("rundll32") && let Some((_, started)) = arguments.split_once(MANAGER)
        {
            let (name, arguments) = started.split_once(' ').unwrap_or((started, ""));
            return of_the_manager(name, arguments);
        }
        return if program.contains(GAMES) { Self::FromTheLibrary } else { Self::Other };
    }

    pub(super) fn is_of_the_manager(self) -> bool
    {
        return matches!(self, Self::Manager | Self::ManagerLaunch | Self::ManagerWindow);
    }
}

/// `name` can have lost its beginning, so only its end is looked at.
fn of_the_manager(name: &str, arguments: &str) -> Program
{
    // The prompt's own arguments have the manager and the game's command in them.
    if name.contains("-shim")
    {
        return Program::Manager;
    }
    let mut words = arguments.split([' ', '"']).filter(|word| return !word.is_empty());
    return match words.next()
    {
        // A double click opens the window.
        None | Some("ui") => Program::ManagerWindow,
        Some(first) if LAUNCHES.contains(&first) || words.any(|word| return LAUNCHES.contains(&word)) => Program::ManagerLaunch,
        Some(_) => Program::Manager,
    };
}

/// The program is in quotes, or goes on until its `.exe`, as a path has spaces.
fn program_and_arguments(command: &str) -> (&str, &str)
{
    if let Some(quoted) = command.strip_prefix('"')
    {
        return quoted.split_once('"').unwrap_or((quoted, ""));
    }
    const ENDING: &str = ".exe";
    if let Some((program, arguments)) = command.split_once(ENDING)
    {
        return (program, arguments.trim_start_matches('"'));
    }
    return command.split_once(' ').unwrap_or((command, ""));
}

#[cfg(test)]
mod tests
{
    use super::Program;

    #[test]
    fn a_command_line_tells_the_kind_of_its_program()
    {
        let shim = "\"\"C:\\Tools\\sa-mod-manager-shim.exe\" --manager C:\\Tools\\sa-mod-manager.exe -- \"D:\\Lib\\steamapps\\common\\Made Up\\game.exe\"\"";
        for (command, program) in [
            (shim, Program::Manager),
            ("\"\"C:\\Tools\\sa-mod-manager.exe\" ui --game \"D:\\Lib\\steamapps\\common\\Made Up\" --steam-prompt\"", Program::ManagerWindow),
            ("\"C:\\Tools\\sa-mod-manager.exe\"", Program::ManagerWindow),
            ("\"\"C:\\Tools\\sa-mod-manager.exe\" launch-active --game D:/Lib\"", Program::ManagerLaunch),
            ("\"\"C:\\Tools\\sa-mod-manager.exe\" environment launch full --game D:/Lib\"", Program::ManagerLaunch),
            ("\"\"C:\\Tools\\sa-mod-manager.exe\" steam history --game D:/Lib\"", Program::Manager),
            ("\"\"C:\\Windows\\rundll32.exe\" x.dll,RunDLL \"C:\\Tools\\sa-mod-manager.exe\" ui D:/Lib\"", Program::ManagerWindow),
            ("\"\"D:\\Lib\\SteamApps\\common\\Made Up\\game.exe\" -a\"", Program::FromTheLibrary),
            ("\"D:/Lib/steamapps/common/Made Up/game.exe -a\"", Program::FromTheLibrary),
            ("\"\"C:\\Browser\\browser.exe\" https://example.org/steamapps/common/\"", Program::Other),
            ("\"game.exe\"", Program::Other),
            ("", Program::Unreadable),
            ("\"\"", Program::Unreadable),
        ]
        {
            assert_eq!(Program::of(command), program, "{command}");
        }
    }
}
