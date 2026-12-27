//! Fixture game folders, mod configs and profiles the run tests build on.

use crate::prelude::FixtureValue;
use crate::prelude::*;

/// Fixture values: the ModLoader ordering under judgment is what these name.
pub(super) const FIRST_LOAD_ORDER: i32 = 100;

pub(super) const SECOND_LOAD_ORDER: i32 = 200;

pub(super) const THIRD_LOAD_ORDER: i32 = 300;

/// A CRLF check compares adjacent bytes.
pub(super) const PAIR_WINDOW: usize = 2;

    /// One mod whose payload root is `payload`, deployed to `modloader/m`.
pub(super) fn single_payload_mod(game_root: &Path, files: &[(&str, &[u8])]) -> PathBuf
{
    let source = game_root.join("sources").join("m");
    for (relative, bytes) in files
    {
        let path = source.join("payload").join(relative);
        fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
        fs::write(&path, bytes).fixture("write fixture");
    }
    let config = game_root
        .join(".sa-mod-manager")
        .join("mods")
        .join("m")
        .join("mod.json");
    write_test_mod_config(
        &config,
        "m",
        &source,
        TestModConfigRoot {
            source: "payload",
            target: "modloader/m",
        },
    );
    write_profile_entries(
        game_root,
        &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
    );
    return config;
}

pub(super) struct TestModConfigRoot<'a>
{
    pub(super) source: &'a str,
    pub(super) target: &'a str,
}

pub(super) fn write_test_mod_config(
    path: &Path,
    id: &str,
    source_root: &Path,
    root: TestModConfigRoot<'_>,
)
{
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
    }
    let text = format!(
        concat!(
            "{{\n",
            "  \"version\": 1,\n",
            "  \"id\": \"{}\",\n",
            "  \"package\": \"{}\",\n",
            "  \"source_root\": \"{}\",\n",
            "  \"enabled\": true,\n",
            "  \"install_roots\": [\n",
            "    {{\n",
            "      \"source\": \"{}\",\n",
            "      \"target\": \"{}\",\n",
            "      \"kind\": \"modloader\",\n",
            "      \"enabled\": true\n",
            "    }}\n",
            "  ]\n",
            "}}\n"
        ),
        json_escape(id),
        json_escape(&source_root.display().to_string()),
        json_escape(&source_root.display().to_string()),
        json_escape(root.source),
        json_escape(root.target)
    );
    fs::write(path, text).fixture("the test fixture is created before this assertion reads it");
}

pub(super) fn write_profile_entries(game_root: &Path, entries: &[ProfileModEntry])
{
    let profile_path = game_root
        .join(".sa-mod-manager")
        .join("profiles")
        .join("default.json");
    let profile = ProfileJson {
        name: "default".to_string(),
        mods: entries.to_vec(),
        ..Default::default()
    };
    write_profile_json_file(&profile_path, game_root, &profile).fixture("the test fixture is created before this assertion reads it");
}

pub(super) enum TestModState
{
    Enabled,
    Disabled,
}

impl TestModState
{
    pub(super) fn as_bool(self) -> bool
    {
        return matches!(self, Self::Enabled);
    }
}

pub(super) fn test_profile_entry(
    id: &str,
    state: TestModState,
    load_order: i32,
    config: &Path,
) -> ProfileModEntry
{
    return ProfileModEntry {
        id: id.to_string(),
        enabled: state.as_bool(),
        load_order,
        config: config.to_path_buf(),
        ..Default::default()
    };
}

pub(super) fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
    // Materialization now requires a real-looking GTA install; give the
    // temp root the executable ensure_supported_install checks for.
    fs::write(root.join("gta_sa.exe"), b"").fixture("the test fixture is created before this assertion reads it");
    return root;
}

pub(super) fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}
