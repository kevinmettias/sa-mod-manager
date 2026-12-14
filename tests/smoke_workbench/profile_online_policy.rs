//! The online policy a profile records and profile-show reports.

use std::fs;
use super::*;

#[test]
fn profile_show_names_the_online_policy()
{
    let root = temp_root("profile-online-show");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let shown = run(&root, &["profile-show", "default", "--game", &game]);
    let shown = String::from_utf8_lossy(&shown.stdout);
    assert!(shown.contains("online : unspecified"), "{shown}");
    run(
        &root,
        &["profile-online", "default", "online", "--game", &game],
    );
    let shown = run(&root, &["profile-show", "default", "--game", &game]);
    let shown = String::from_utf8_lossy(&shown.stdout);
    assert!(shown.contains("online : online"), "{shown}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
