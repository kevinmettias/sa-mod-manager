// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;
use sha2::{Digest, Sha256};

/// Overwrite and compatibility badges for one profile, cached against a cheap
/// revision of the inputs they depend on (the profile file, every member's
/// `mod.json`, and the profile's ModLoader priority overrides).
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct BadgeCacheFile
{
    pub(crate) version: u32,
    pub(crate) revision: String,
    pub(crate) computed_unix: u64,
    pub(crate) overwrite: BTreeMap<String, ModOverwriteState>,
    pub(crate) game_compat: BTreeMap<String, GameCompatEvaluation>,
}

/// A cheap revision over everything the badges are derived from. It changes on
/// membership, load order, options, winners and ModLoader priority edits, so a
/// matching cache cannot describe a different profile.
pub(crate) fn badge_revision(game_root: &Path, profile: &str) -> Option<String>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile)));
    let profile_bytes = fs::read(&profile_path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&profile_bytes);
    if let Ok(parsed) = read_profile_json(&profile_path)
    {
        for entry in &parsed.mods
        {
            hasher.update(entry.id.as_bytes());
            if let Ok(bytes) = fs::read(&entry.config)
            {
                hasher.update(&bytes);
            }
            // A re-import can change the provided file tree without changing
            // mod.json; the import manifest records the source tree hash.
            if let Ok(bytes) = fs::read(
                state_directory(game_root)
                    .join("library")
                    .join(safe_name(&entry.id))
                    .join("import.json"),
            )
            {
                hasher.update(&bytes);
            }
        }
    }
    let overrides_path_value = overrides_path(game_root, profile);
    if let Ok(bytes) = fs::read(overrides_path_value)
    {
        hasher.update(&bytes);
    }
    // The compatibility badges depend on the recorded game version.
    if let Ok(bytes) = fs::read(
        state_directory(game_root).join("game").join("version.json"),
    )
    {
        hasher.update(&bytes);
    }
    let hex = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    return Some(format!("sha256:{hex}"));
}

fn overrides_path(game_root: &Path, profile: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("modloader_priority")
        .join(format!("{}.json", safe_name(profile)));
}

pub(crate) fn load_badge_cache(
    game_root: &Path,
    profile: &str,
    revision: &str,
) -> Option<BadgeCacheFile>
{
    let badge_cache_path_value = badge_cache_path(game_root, profile);
    let text = read_capped(&badge_cache_path_value, MAX_CONTROL_FILE_BYTES).ok()?;
    let cache: BadgeCacheFile = serde_json::from_str(&text).ok()?;
    if cache.version != 1 || cache.revision != revision
    {
        return None;
    }
    return Some(cache);
}

pub(crate) fn store_badge_cache(
    game_root: &Path,
    profile: &str,
    cache: &BadgeCacheFile,
) -> Result<PathBuf, AppError>
{
    let path = badge_cache_path(game_root, profile);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(cache)
        .map_err(|err| AppError::Tool(format!("serialize badge cache: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

fn badge_cache_directory(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("badge-cache");
}

fn badge_cache_path(game_root: &Path, profile: &str) -> PathBuf
{
    return badge_cache_directory(game_root).join(format!("{}.json", safe_name(profile)));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn cache_round_trips_only_for_the_matching_revision()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-badge-cache-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[]}"#,
        )
        .fixture("profile");
        let revision = badge_revision(&root, "p").fixture("revision");
        let cache = BadgeCacheFile {
            version: 1,
            revision: revision.clone(),
            computed_unix: 1,
            overwrite: BTreeMap::from([(
                "m".to_string(),
                ModOverwriteState {
                    wins: 1,
                    ..ModOverwriteState::default()
                },
            )]),
            game_compat: BTreeMap::new(),
        };
        store_badge_cache(&root, "p", &cache).fixture("store");
        let loaded = load_badge_cache(&root, "p", &revision).fixture("load");
        assert_eq!(loaded.overwrite.get("m").expect("an overwrite entry for m").wins, 1);
        assert!(load_badge_cache(&root, "p", "sha256:other").is_none());

        // Changing the profile invalidates the revision.
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[],"launch_args":["-x"]}"#,
        )
        .fixture("change profile");
        let changed = badge_revision(&root, "p").fixture("changed revision");
        assert_ne!(changed, revision);

        // A re-import's manifest also invalidates the revision, once the mod is
        // a profile member.
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config parent")).fixture("mods");
        fs::write(&config, r#"{"version":1,"id":"m","package":"x","enabled":true}"#)
            .fixture("mod config");
        fs::write(
            profiles.join("p.json"),
            format!(
                r#"{{"version":1,"name":"p","mods":[{{"id":"m","enabled":true,"load_order":0,"config":{}}}]}}"#,
                serde_json::to_string(&config).fixture("config path")
            ),
        )
        .fixture("profile with member");
        let library = state_directory(&root).join("library").join("m");
        fs::create_dir_all(&library).fixture("library");
        fs::write(library.join("import.json"), r#"{"source_tree_sha256":"a"}"#)
            .fixture("manifest");
        let before = badge_revision(&root, "p").fixture("before");
        fs::write(library.join("import.json"), r#"{"source_tree_sha256":"b"}"#)
            .fixture("change manifest");
        let after = badge_revision(&root, "p").fixture("after");
        assert_ne!(before, after);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
