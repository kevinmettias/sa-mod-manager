//! Fixture writers for declared-dependency tests: temporary game roots, mod configs with package metadata, and profile rows.

use crate::prelude::FixtureValue;
use super::*;

pub(super) fn write_json(path: &Path, value: &serde_json::Value)
{
    fs::create_dir_all(path.parent().fixture("parent")).fixture("create dirs");
    fs::write(
        path,
        serde_json::to_string_pretty(value).fixture("serialize fixture"),
    )
    .fixture("write fixture");
}

pub(super) fn fixture_root() -> PathBuf
{
    // Nanosecond stamp: two tests in one process must not share a fixture.
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-declared-{}-{stamp}",
        std::process::id()
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root).fixture("clear fixture");
    }
    fs::create_dir_all(&root).fixture("create fixture");
    return root;
}

pub(super) fn declared_entry(kind: &str, id: &str) -> serde_json::Value
{
    return serde_json::json!({
        "id": id,
        "kind": kind,
        "mandatory": true,
    });
}

/// How one mod config's metadata document declares its dependencies.
pub(super) struct DeclaredFixture<'a>
{
    pub(super) metadata_id: &'a str,
    pub(super) format: &'a str,
    pub(super) depends: &'a [&'a str],
    /// `requires` entries carrying a version predicate.
    pub(super) versioned_depends: &'a [(&'a str, &'a str)],
    pub(super) breaks: &'a [&'a str],
}

/// One mod config with Fabric metadata declaring `depends`/`breaks`.
/// The dependency lists a fixture mod declares.
pub(super) struct ModLinks<'a>
{
    pub(super) depends: &'a [&'a str],
    pub(super) breaks: &'a [&'a str],
}

pub(super) fn write_mod(root: &Path, id: &str, metadata_id: &str, links: ModLinks<'_>)
{
    let fixture = DeclaredFixture {
        metadata_id,
        format: "fabric",
        depends: links.depends,
        versioned_depends: &[],
        breaks: links.breaks,
    };
    write_mod_fixture(root, id, &fixture);
}

pub(super) fn write_mod_fixture(root: &Path, id: &str, fixture: &DeclaredFixture<'_>)
{
    let mut dependencies: Vec<serde_json::Value> = Vec::new();
    dependencies.extend(
        fixture
            .depends
            .iter()
            .map(|dependency| declared_entry("requires", dependency)),
    );
    dependencies.extend(
        fixture
            .versioned_depends
            .iter()
            .map(|(dependency, version)| {
                serde_json::json!({
                    "id": dependency,
                    "kind": "requires",
                    "mandatory": true,
                    "version": version,
                })
            }),
    );
    dependencies.extend(
        fixture
            .breaks
            .iter()
            .map(|dependency| declared_entry("conflicts", dependency)),
    );
    write_json(
        &state_directory(root).join("mods").join(id).join("mod.json"),
        &serde_json::json!({
            "version": 1,
            "id": id,
            "package": root.join("packages").join(id).display().to_string(),
            "enabled": true,
            "install_roots": [],
            "package_metadata": [{
                "source": "metadata",
                "format": fixture.format,
                "id": fixture.metadata_id,
                "name": fixture.metadata_id,
                "version": "1.0.0",
                "dependencies": dependencies
            }]
        }),
    );
}

/// Whether a fixture profile row is enabled.
#[derive(Clone, Copy)]
pub(super) enum ProfileRowState
{
    Enabled,
    Disabled,
}

impl ProfileRowState
{
    pub(super) fn is_enabled(self) -> bool
    {
        return matches!(self, ProfileRowState::Enabled);
    }
}

pub(super) fn write_profile_row(root: &Path, id: &str, state: ProfileRowState)
{
    let path = state_directory(root).join("profiles").join("test.json");
    let mut profile: serde_json::Value = if path.exists()
    {
        serde_json::from_str(&fs::read_to_string(&path).fixture("read profile"))
            .fixture("parse profile")
    }
    else
    {
        serde_json::json!({
            "version": 1,
            "name": "test",
            "game_root": root.display().to_string(),
            "mods": []
        })
    };
    let mods = profile
        .get_mut("mods")
        .and_then(serde_json::Value::as_array_mut)
        .fixture("mods array");
    mods.push(serde_json::json!({
        "id": id,
        "enabled": state.is_enabled(),
        "load_order": mods.len() as i64,
        "config": state_directory(root).join("mods").join(id).join("mod.json").display().to_string(),
    }));
    write_json(&path, &profile);
}

pub(super) fn status_of<'a>(requirements: &'a [DeclaredRequirement], dependency: &str) -> &'a str
{
    return &requirements
        .iter()
        .find(|requirement| requirement.dependency == dependency)
        .fixture("requirement is listed")
        .status;
}
