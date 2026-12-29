//! Installing, removing and checking the Steam launch prompt that intercepts the game's Steam launch.

use super::super::super::window::ManagerWindow;
use super::{SteamInterceptRequest, install_steam_intercept, remove_steam_intercept, PathBuf, AppError};
use crate::workspace::SteamInterceptReport;

impl ManagerWindow
{
    pub(crate) fn install_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match Self::steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            keep_own: true,
            dry_run: false,
        };
        match install_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                let told = turned_on_in_words(&report);
                self.status = told.lines().next().unwrap_or_default().to_string();
                self.summaries.steam_intercept = Some(told);
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(crate) fn remove_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match Self::steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            keep_own: false,
            dry_run: false,
        };
        match remove_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                let told = match report.changed
                {
                    0 => "It was off already".to_string(),
                    games => format!("Turned off for {}", games_in_words(games)),
                };
                self.summaries.steam_intercept = Some(told.clone());
                self.status = told;
            }
            Err(err) => self.record_error(err),
        }
    }

    /// This program and the one that asks before a game from Steam starts.
    pub(crate) fn steam_intercept_request() -> Result<(PathBuf, PathBuf), AppError>
    {
        let manager = std::env::current_exe()?;
        let shim = manager
            .parent()
            .map(|parent| parent.join("sa-mod-manager-shim.exe"))
            .unwrap_or_else(|| PathBuf::from("sa-mod-manager-shim.exe"));
        return Ok((manager, shim));
    }

}

fn games_in_words(games: usize) -> String
{
    return if games == 1 { "1 game".to_string() } else { format!("{games} games") };
}

/// For how many games Steam asks from now on, and which were passed over, each in a
/// line of its own.
fn turned_on_in_words(report: &SteamInterceptReport) -> String
{
    let own: Vec<_> = report.targets.iter().filter(|target| return target.keeps_own).collect();
    let mut lines = vec![match report.changed
    {
        0 if own.is_empty() => "It was on for all of them already".to_string(),
        0 => "Nothing was changed".to_string(),
        games => format!("Turned on for {}", games_in_words(games)),
    }];
    for game in own
    {
        lines.push(format!(
            "{} has launch options of its own and was passed over: {}. Take them out in Steam, under Properties of the game, to have it ask as well.",
            game.display_name, game.current
        ));
    }
    lines.extend(report.backup.as_ref().map(|copy| return format!("A copy of Steam's settings from before is in {copy}")));
    return lines.join("\n");
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::SteamInterceptTarget;

    #[test]
    fn a_game_with_launch_options_of_its_own_is_named()
    {
        let game = |name: &str, keeps_own| return SteamInterceptTarget {
            app_id: "1".to_string(),
            game_root: String::new(),
            display_name: name.to_string(),
            current: "-novid".to_string(),
            proposed: String::new(),
            keeps_own,
        };
        let report = |changed, targets, backup: Option<&str>| return SteamInterceptReport {
            localconfig: String::new(),
            account: String::new(),
            steam_root: String::new(),
            shim: String::new(),
            manager: String::new(),
            steam_running: false,
            dry_run: false,
            backup: backup.map(str::to_string),
            changed,
            targets,
        };
        let told = turned_on_in_words(&report(1, vec![game("One", false), game("Two", true)], Some("X:/copy")));
        let lines: Vec<&str> = told.lines().collect();
        assert_eq!(lines.first(), Some(&"Turned on for 1 game"));
        assert!(lines.get(1).is_some_and(|line| return line.starts_with("Two has launch options of its own and was passed over: -novid.")), "{told}");
        assert_eq!(lines.get(2), Some(&"A copy of Steam's settings from before is in X:/copy"));
        assert_eq!(turned_on_in_words(&report(0, vec![game("One", false)], None)), "It was on for all of them already");
        assert_eq!(turned_on_in_words(&report(0, vec![game("Two", true)], None)).lines().next(), Some("Nothing was changed"));
    }
}
