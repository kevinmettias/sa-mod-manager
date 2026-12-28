//! Which running programs count as a game of an install.

use super::{install_running_since, running_install_programs};
use crate::prelude::*;
use crate::test_support::FixtureValue;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

#[test]
fn a_game_started_through_a_short_path_counts_as_running()
{
    let root = env::temp_dir().join(format!("sa-mod-manager-started-by-short-path-{}", std::process::id()));
    fs::create_dir_all(&root).fixture("create the install");
    let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
    fs::copy(&shell, root.join("gta_sa.exe")).fixture("the stand-in game");
    let short_root = short_path(&root);
    if short_root == root
    {
        eprintln!("skipped: this drive keeps no short names");
        fs::remove_dir_all(&root).fixture("remove fixture");
        return;
    }
    let mut game = Command::new(short_root.join("gta_sa.exe"))
        .raw_arg("/C \"ping -n 6 127.0.0.1 >nul\"")
        .stdout(Stdio::null())
        .spawn()
        .fixture("start the stand-in game");

    let by_long_path = running_install_programs(&root);
    let by_short_path = running_install_programs(&short_root);
    let since = install_running_since(&root);
    let _ = game.kill();
    game.wait().fixture("the game closes");

    assert_eq!(by_long_path, [game.id()], "asked with the long path");
    assert_eq!(by_short_path, [game.id()], "asked with the short path");
    assert!(since.is_some_and(|since| return unix_now().abs_diff(since) < 60), "{since:?}");
    assert_eq!(install_running_since(&root), None, "it is over");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The 8.3 form of `path`, or `path` itself where the drive keeps none.
fn short_path(path: &Path) -> PathBuf
{
    let output = Command::new("cmd")
        .raw_arg(format!("/D /C for %I in (\"{}\") do @echo %~sI", path.display()))
        .output()
        .fixture("ask for the short path");
    return PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
}
