//! Save sets through the real binary where a save folder is used by more than one install, or holds saves no set has.

mod harness;

use harness::*;
use std::fs;
use std::path::{Path, PathBuf};

/// Game installs that save in one folder.
struct SharedFolder
{
    root: PathBuf,
    folder: String,
    save: PathBuf,
}

impl SharedFolder
{
    /// The folder with a save in it.
    fn with_save(name: &str, body: &str) -> Self
    {
        let root = temp_root(name);
        let live = root.join("saves");
        fs::create_dir_all(&live).expect("create the save folder");
        let save = live.join("GTASAsf1.b");
        fs::write(&save, body).expect("a save from before");
        return Self { folder: live.display().to_string(), root, save };
    }

    /// An install, and its set made as `kind` says.
    fn install(&self, name: &str, set: &str, kind: &[&str]) -> PathBuf
    {
        let install = self.root.join(name);
        fs::create_dir_all(&install).expect("create an install");
        fs::write(install.join("gta_sa.exe"), b"exe").expect("write the executable");
        run(&install, &[&["saves", "set", "create", set, "--save-root", &self.folder], kind].concat());
        return install;
    }

    /// Begin a session, whose manager then exits, and return what it printed.
    fn begin(&self, install: &Path, set: &str) -> String
    {
        let begin = ["saves", "session", "begin", "--set", set, "--save-root", &self.folder, "--allow-cloud"];
        let output = run(install, &begin);
        return format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// One whole session; returns what the game started with.
    fn play(&self, install: &Path, set: &str, progress: &str) -> String
    {
        self.begin(install, set);
        let started = self.read();
        self.write(progress);
        run(install, &["saves", "session", "end"]);
        return started;
    }

    fn read(&self) -> String
    {
        return fs::read_to_string(&self.save).unwrap_or_else(|_| return "no save".to_string());
    }

    fn write(&self, body: &str)
    {
        fs::write(&self.save, body).expect("the game saves");
    }

    /// Make the locks on this folder as old as those of a session that ended
    /// long ago.
    fn age_locks(&self)
    {
        let locks = test_settings_root().join("sa-mod-manager").join("save-root-locks");
        let mut aged = Vec::new();
        for path in fs::read_dir(locks).expect("the locks").flatten().map(|entry| return entry.path())
        {
            let text = fs::read_to_string(&path).unwrap_or_default();
            if text.contains(&self.folder)
            {
                let lines = text.lines().map(|line| return if line.starts_with("created=") { "created=1" } else { line });
                fs::write(&path, lines.collect::<Vec<_>>().join("\n")).expect("age the lock");
                aged.push(path);
            }
        }
        assert_eq!(aged.len(), 1, "the folder has one lock");
    }

    fn remove(self)
    {
        fs::remove_dir_all(&self.root).expect("remove the fixture");
    }
}

#[test]
fn two_installs_keep_their_own_saves()
{
    let shared = SharedFolder::with_save("shared-two-installs", "from before");
    let [first, second] = ["first", "second"].map(|name| return shared.install(name, "main", &[]));
    assert_eq!(shared.play(&first, "main", "first, one"), "from before");
    assert_eq!(shared.play(&second, "main", "second, one"), "from before", "the first's play is not the second's");
    shared.write("second, without the manager");

    assert_eq!(shared.play(&first, "main", "first, two"), "first, one", "the second's play is not the first's");
    assert_eq!(shared.play(&second, "main", "second, two"), "second, without the manager", "and is not lost");
    shared.remove();
}

#[test]
fn an_install_that_is_unplugged_keeps_its_play()
{
    let shared = SharedFolder::with_save("shared-unplugged", "from before");
    let [first, second] = ["first", "second"].map(|name| return shared.install(name, "main", &[]));
    shared.play(&second, "main", "second, one");
    shared.play(&first, "main", "first, one");
    let away = shared.root.join("away");
    fs::rename(&first, &away).expect("unplug the first");

    let said = shared.begin(&second, "main");
    assert_eq!(shared.read(), "second, one", "the second goes on from its own");
    assert!(said.contains("not there now"), "{said}");
    run(&second, &["saves", "session", "end"]);
    fs::rename(&away, &first).expect("plug the first in again");
    assert_eq!(shared.play(&first, "main", "first, two"), "first, one");
    assert_eq!(shared.play(&second, "main", "second, two"), "second, one");
    shared.remove();
}

#[test]
fn a_session_killed_in_one_install_does_not_hold_up_the_other()
{
    let shared = SharedFolder::with_save("shared-killed", "from before");
    let [first, second] = ["first", "second"].map(|name| return shared.install(name, "main", &[]));
    shared.begin(&first, "main");
    shared.write("first, killed");

    assert_eq!(shared.play(&second, "main", "second, one"), "from before");
    assert_eq!(shared.play(&first, "main", "first, two"), "first, killed");
    shared.remove();
}

#[test]
fn a_session_of_an_unplugged_install_does_not_undo_what_was_played_since()
{
    let shared = SharedFolder::with_save("shared-killed-unplugged", "from before");
    let [first, second] = ["first", "second"].map(|name| return shared.install(name, "main", &[]));
    shared.begin(&first, "main");
    shared.write("first, killed");
    let away = shared.root.join("away");
    fs::rename(&first, &away).expect("unplug the first");
    shared.age_locks();
    shared.play(&second, "main", "second, one");
    fs::rename(&away, &first).expect("plug the first in again");

    run(&first, &["saves", "session", "recover"]);
    assert_eq!(shared.read(), "second, one", "the first leaves the folder alone");
    assert_eq!(shared.play(&second, "main", "second, two"), "second, one");
    assert_eq!(shared.play(&first, "main", "first, two"), "from before", "and goes on from its own");
    shared.remove();
}

#[test]
fn a_set_does_not_go_on_from_the_play_of_an_unplugged_install()
{
    let shared = SharedFolder::with_save("shared-killed-guest", "from before");
    let [first, second] = ["first", "second"].map(|name| return shared.install(name, "main", &[]));
    shared.play(&second, "main", "second, one");
    shared.begin(&first, "main");
    shared.write("first, killed");
    let away = shared.root.join("away");
    fs::rename(&first, &away).expect("unplug the first");
    shared.age_locks();

    assert_eq!(shared.play(&second, "main", "second, two"), "second, one");
    fs::rename(&away, &first).expect("plug the first in again");
    assert_eq!(shared.play(&first, "main", "first, two"), "from before");
    assert_eq!(shared.play(&second, "main", "second, three"), "second, two");
    shared.remove();
}

#[test]
fn a_snapshot_taken_during_a_session_goes_back_to_its_set()
{
    let shared = SharedFolder::with_save("snapshot-of-a-guest", "the player's own");
    let game = shared.install("game", "fresh", &["--empty"]);
    let backups = shared.root.join("backups").display().to_string();
    let folders = ["--save-backup-dir", backups.as_str(), "--save-root", shared.folder.as_str()];
    let packages = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("packages").display().to_string();
    let env = [("SA_MOD_MANAGER_PACKAGE_ROOTS", packages.as_str())];
    shared.begin(&game, "fresh");
    shared.write("played");
    let taken = run_with_env(&game, &[&["saves", "snapshot"], &folders[..]].concat(), &env);
    let taken = String::from_utf8_lossy(&taken.stdout).to_string();
    let snapshot = taken.lines().find_map(|line| return line.strip_prefix("snapshot: ")).expect("its name").trim();
    shared.write("played on");
    run(&game, &["saves", "session", "end"]);
    assert_eq!(shared.read(), "the player's own");

    run_with_env(&game, &[&["saves", "restore", snapshot, "--yes", "--force"], &folders[..]].concat(), &env);
    assert_eq!(shared.read(), "the player's own", "which the snapshot does not replace");
    assert_eq!(shared.play(&game, "fresh", "later"), "played");
    shared.remove();
}
