//! Test fixtures: a scratch game folder with two archived mod versions, and two mods with pending manual updates.

use crate::prelude::FixtureValue;
use super::*;

/// Fixture values: the update plan under judgment is what these name.
pub(super) const SAMPLE_DOWNLOAD_SIZE: u64 = 10;

pub(super) const SAMPLE_ITEM_COUNT: usize = 2;

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub(super) fn write_zip(path: &Path, name: &str, body: &[u8])
{
    let file = fs::File::create(path).fixture("create zip");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file(name, options).fixture("start zip entry");
    use std::io::Write;
    zip.write_all(body).fixture("write zip entry");
    zip.finish().fixture("finish zip");
}

/// Fixture paths handed back by `fixture`.
pub(super) struct UpdateFixture
{
    pub(super) root: PathBuf,
    pub(super) v1: PathBuf,
    pub(super) v2: PathBuf,
}

pub(super) fn fixture() -> UpdateFixture
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-update-apply-{}-{}-{}",
        std::process::id(),
        unix_now(),
        unique
    ));
    let game = root.join("game");
    fs::create_dir_all(&game).fixture("create game");
    fs::write(game.join("gta_sa.exe"), b"exe").fixture("write exe");
    let v1 = root.join("v1.zip");
    let v2 = root.join("v2.zip");
    write_zip(&v1, "Mod.asi", b"one");
    write_zip(&v2, "Mod.asi", b"two");
    return UpdateFixture { root, v1, v2 };
}

/// Two imported mods, each with a confirmed manual update to 2.0 and no
/// local archive, so applying must fail on the download.
/// Fixture paths handed back by `two_mods_with_pending_updates`.
pub(super) struct PendingUpdateCase
{
    pub(super) root: PathBuf,
    pub(super) game: PathBuf,
}

pub(super) fn two_mods_with_pending_updates() -> PendingUpdateCase
{
    let UpdateFixture { root, v1, v2: _v2 } = fixture();
    let game = root.join("game");
    let options = CommandOptions {
        game_root: game.clone(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    for id in ["a", "b"]
    {
        import_package_with_options_as(ImportRequest {
        package: &v1,
        options: &options,
        include_all_options: false,
        refresh_roots: false,
        as_id: Some(id),
    })
            .fixture("import");
        set_mod_release_version(&game, id, Some("1.0"), Some("numeric"))
            .fixture("release version");
        let source = ModUpdateSource {
            kind: crate::model::UpdateSourceKind::Manual,
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, id, Some(&source)).fixture("source");
    }
    let profiles = state_directory(&game).join("profiles");
    fs::create_dir_all(&profiles).fixture("profiles");
    fs::write(
        profiles.join("default.json"),
        r#"{"version":1,"name":"default","mods":[]}"#,
    )
    .fixture("profile");
    return PendingUpdateCase { root, game };
}
