//! Tests of copy-on-write environments, and the fixture game install and profile they all build from.

use super::*;
use crate::prelude::FixtureValue;

mod write_isolation;
mod environment_contents;
mod staged_build;
mod build_refusals;
mod recipe_digest;
mod staleness;
mod verification;
mod rebuild;
mod launch;
mod modloader_refresh;

/// Fixture values: the environment under judgment is what these name.
const SAMPLE_PAGE_BYTES: usize = 4096;
const SAMPLE_LOAD_ORDER: i32 = 100;
const SAMPLE_SECOND_LOAD_ORDER: i32 = 200;
const SAMPLE_OVERLAY_COUNT: usize = 3;
const SAMPLE_OVERLAY_MIN: usize = 2;
const SAMPLE_FILE_BYTES: u64 = 4;
const SAMPLE_RECORD_SECS: u64 = 2;
const SAMPLE_DISK_NEEDED: u64 = 256 * 1024 * 1024;
const SAMPLE_DISK_AVAILABLE: u64 = 10 * 1024 * 1024;
const SAMPLE_DISK_SHORTFALL_INPUT: u64 = 300 * 1024 * 1024;
const SAMPLE_MTIME_SKEW_SECS: u64 = 5;
const SAMPLE_TAMPER_XOR: u8 = 0xff;
const SAMPLE_SEVEN_BYTE: u8 = 7;
const SAMPLE_NINE_BYTE: u8 = 9;

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

fn fixture() -> PathBuf
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-cow-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    fs::create_dir_all(root.join("models")).fixture("create models");
    fs::create_dir_all(root.join("data")).fixture("create data");
    fs::create_dir_all(root.join("modloader")).fixture("create modloader");
    fs::write(
        root.join("modloader").join("modloader.ini"),
        "[Folder.Config]\nProfile = Default\n",
    )
    .fixture("write modloader ini");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
    fs::write(root.join("models").join("bar.img"), vec![SAMPLE_SEVEN_BYTE; SAMPLE_PAGE_BYTES])
        .fixture("write img");
    fs::write(root.join("data").join("base.dat"), b"base").fixture("write base");
    let source = state_directory(&root).join("library").join("m").join("source");
    fs::create_dir_all(source.join("payload")).fixture("create payload");
    fs::write(source.join("payload").join("mod.dat"), b"modded").fixture("write mod");
    fs::write(source.join("payload").join("new.dat"), b"new").fixture("write new");
    let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
    fs::create_dir_all(config_path.parent().fixture("config parent")).fixture("create mod dir");
    fs::write(
        &config_path,
        format!(
            r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":"data","kind":"modloader","enabled":true,"optional":false}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write config");
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "m".to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: config_path,
        root_overrides: BTreeMap::new(),
    });
    write_profile_json(&root, &profile).fixture("write profile");
    return root;
}
