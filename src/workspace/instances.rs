// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the instance record under judgment is what this names.
#[cfg(test)]
const SAMPLE_LAST_SEEN: u64 = 7;

/// A game installation remembered across invocations. The registry lets a user
/// switch between installs (SA, GTA IV, Saints Row) by id instead of retyping a
/// path, and records which variants the install exposes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct GameInstance
{
    pub(crate) id: String,
    pub(crate) adapter: String,
    pub(crate) root: String,
    pub(crate) display_name: String,
    #[serde(default)]
    pub(crate) variants: Vec<String>,
    #[serde(default)]
    pub(crate) last_seen_unix: u64,
}

#[derive(Serialize, Deserialize)]
struct RegistryFile
{
    #[serde(default = "registry_version")]
    version: u32,
    #[serde(default)]
    instances: Vec<GameInstance>,
    #[serde(default)]
    last_used: Option<String>,
}

fn registry_version() -> u32
{
    return 1;
}

impl Default for RegistryFile
{
    fn default() -> Self
    {
        return Self {
            version: registry_version(),
            instances: Vec::new(),
            last_used: None,
        };
    }
}

/// Where the instance registry lives: next to the user config file.
pub(crate) fn instance_registry_path() -> Option<PathBuf>
{
    return crate::settings::manager_config_directory().map(|dir| dir.join("instances.json"));
}

pub(crate) fn load_instances() -> Vec<GameInstance>
{
    let Some(path) = instance_registry_path() else {
        return Vec::new();
    };
    return read_registry_file(&path).instances;
}

/// Merge discovered installs into the registry (matched by stable id), stamping
/// the discovery time. Returns the registry path that was written.
pub(crate) fn register_installs(installs: &[GameInstall]) -> Result<Option<PathBuf>, AppError>
{
    let now = unix_now();
    let records: Vec<GameInstance> = installs
        .iter()
        .map(|install| GameInstance {
            id: install.id.clone(),
            adapter: install.adapter.as_str().to_string(),
            root: install.root.clone(),
            display_name: install.display_name.clone(),
            variants: install.variants.iter().map(|variant| variant.id.clone()).collect(),
            last_seen_unix: now,
        })
        .collect();
    return register_instances(records);
}

/// Merge discovered external-package installs into the registry by open game
/// id (matched by stable id), stamping the discovery time.
pub(crate) fn register_external_installs(
    installs: &[crate::game::ExternalInstall],
) -> Result<Option<PathBuf>, AppError>
{
    let now = unix_now();
    let records: Vec<GameInstance> = installs
        .iter()
        .map(|install| GameInstance {
            id: safe_name(&format!("{}-{}", install.game, install.root.display())),
            adapter: install.game.as_str().to_string(),
            root: install.root.display().to_string(),
            display_name: install.display_name.clone(),
            variants: install.variants.iter().map(|variant| variant.id.clone()).collect(),
            last_seen_unix: now,
        })
        .collect();
    return register_instances(records);
}

fn register_instances(records: Vec<GameInstance>) -> Result<Option<PathBuf>, AppError>
{
    let Some(path) = instance_registry_path() else
    {
        return Ok(None);
    };
    let mut file = read_registry_for_update(&path)?;
    for record in records
    {
        if let Some(existing) = file.instances.iter_mut().find(|item| item.id == record.id)
        {
            *existing = record;
        }
        else
        {
            file.instances.push(record);
        }
    }
    file.instances.sort_by(|left, right| left.id.cmp(&right.id));
    if file.last_used.is_none()
    {
        file.last_used = file.instances.first().map(|item| item.id.clone());
    }
    write_registry_file(&path, &file)?;
    return Ok(Some(path));
}

/// Record which instance was most recently selected by id.
pub(crate) fn mark_instance_used(id: &str)
{
    let Some(path) = instance_registry_path() else {
        return;
    };
    let mut file = match read_registry_for_update(&path)
    {
        Ok(file) => file,
        Err(err) =>
        {
            log_warn!("could not update the instance registry: {err}");
            return;
        }
    };
    file.last_used = Some(id.to_string());
    if let Some(record) = file.instances.iter_mut().find(|item| item.id == id)
    {
        record.last_seen_unix = unix_now();
    }
    if let Err(err) = write_registry_file(&path, &file)
    {
        log_warn!("could not update the instance registry: {err}");
    }
}

/// Folders to scan when `games` gets no explicit `--roots`: the last-used
/// install's parent and every registered install's parent. Registered installs
/// are already known, so omitting them would show a narrower list than the
/// manager actually manages.
pub(crate) fn discovery_roots(default_root: &Path, instances: &[GameInstance]) -> Vec<PathBuf>
{
    let mut roots = Vec::new();
    if let Some(parent) = default_root.parent()
    {
        roots.push(parent.to_path_buf());
    }
    for instance in instances
    {
        let Some(parent) = Path::new(&instance.root).parent() else
        {
            continue;
        };
        let normalized_parent = parent.to_string_lossy().replace('\\', "/");
        let duplicate = roots.iter().any(|root| {
            let normalized_root = root.to_string_lossy().replace('\\', "/");
            normalized_root.eq_ignore_ascii_case(&normalized_parent)
        });
        if !duplicate
        {
            roots.push(parent.to_path_buf());
        }
    }
    return roots;
}

/// The root of the most recently used registered instance, if it still looks
/// like a supported install. Used as a fallback when the manager is not run from
/// inside the game folder.
pub(crate) fn last_used_instance_root() -> Option<PathBuf>
{
    let path = instance_registry_path()?;
    let file = read_registry_file(&path);
    let id = file.last_used?;
    let record = file.instances.into_iter().find(|item| item.id == id)?;
    let root = PathBuf::from(record.root);
    if crate::game::game_root_is_recognized(&root)
        && crate::game::ensure_unambiguous_root(&root).is_ok()
    {
        return Some(root);
    }
    return None;
}

/// Resolve `--install <id|path>` to a game root. A directory path is accepted
/// directly (and must still look like a supported install); a bare value is
/// matched against registered ids, then display names.
// ambiguity-entry: instance root resolution
pub(crate) fn resolve_instance_root(selector: &str) -> Result<PathBuf, AppError>
{
    let trimmed = selector.trim();
    let as_path = PathBuf::from(trimmed);
    if as_path.exists()
    {
        if crate::game::game_root_is_recognized(&as_path)
        {
            let root = crate::game::install_root_for(&as_path);
            crate::game::ensure_unambiguous_root(&root)?;
            return Ok(root);
        }
        return Err(AppError::Usage(format!(
            "`{}` is not a supported game install (no compiled adapter or package matches it)",
            as_path.display()
        )));
    }
    let instances = load_instances();
    let record = select_instance(&instances, trimmed)?;
    let root = PathBuf::from(&record.root);
    if !crate::game::game_root_is_recognized(&root)
    {
        if let Ok(game) = crate::model::GameId::parse(&record.adapter)
            && let Ok(package_roots) = crate::capabilities::platform_package_roots()
            && let Ok(packages) = crate::capabilities::load_packages(&package_roots)
            && matches!(
                crate::game::resolve_game_id(&game, &packages),
                crate::game::GameResolution::MissingAdapter(_)
            )
        {
            return Err(AppError::Usage(format!(
                "registered instance `{}` needs a package for game `{}` (missing adapter) at {}",
                record.id,
                game,
                root.display()
            )));
        }
        return Err(AppError::Usage(format!(
            "registered instance `{}` no longer points at a supported install ({})",
            record.id,
            root.display()
        )));
    }
    crate::game::ensure_unambiguous_root(&root)?;
    mark_instance_used(&record.id);
    return Ok(root);
}

/// The registered instance a bare `--install` value names: an id, else a
/// display name. Installs of one game share a display name, so a name that
/// fits several is refused rather than resolved to whichever is listed first.
fn select_instance<'a>(instances: &'a [GameInstance], selector: &str) -> Result<&'a GameInstance, AppError>
{
    if let Some(record) = instances.iter().find(|item| item.id == selector)
    {
        return Ok(record);
    }
    let named: Vec<&GameInstance> = instances
        .iter()
        .filter(|item| item.display_name.eq_ignore_ascii_case(selector))
        .collect();
    return match named.as_slice()
    {
        [record] => Ok(record),
        [] => Err(AppError::Usage(format!(
            "unknown game instance `{selector}`; run `games --register` to record installs, or pass a path"
        ))),
        several => Err(AppError::Usage(format!(
            "`{selector}` names {} registered installs ({}); pass one of their ids or a path",
            several.len(),
            several.iter().map(|item| item.id.as_str()).collect::<Vec<_>>().join(", ")
        ))),
    };
}

/// Remove an instance from the registry (the files on disk are untouched).
pub(crate) fn unregister_instance(id: &str) -> Result<bool, AppError>
{
    let Some(path) = instance_registry_path() else {
        return Ok(false);
    };
    let mut file = read_registry_for_update(&path)?;
    if !try_remove_instance_from_registry(&mut file, id)
    {
        return Ok(false);
    }
    write_registry_file(&path, &file)?;
    return Ok(true);
}

/// Drop one recorded instance by id. Clears `last_used` when it pointed at the
/// removed record, and reports whether anything was removed.
fn try_remove_instance_from_registry(file: &mut RegistryFile, id: &str) -> bool
{
    let before = file.instances.len();
    file.instances.retain(|item| item.id != id);
    if file.instances.len() == before
    {
        return false;
    }
    if file.last_used.as_deref() == Some(id)
    {
        file.last_used = file.instances.first().map(|item| item.id.clone());
    }
    return true;
}

/// Render the registry for humans (used by tests).
#[cfg(test)]
pub(crate) fn render_instances(instances: &[GameInstance]) -> String
{
    let mut out = String::new();
    for instance in instances
    {
        let variants = if instance.variants.is_empty()
        {
            String::new()
        }
        else
        {
            format!(" [{}]", instance.variants.join(", "))
        };
        out.push_str(&format!(
            "{}  {}  {}{}\n",
            instance.id, instance.adapter, instance.root, variants
        ));
    }
    return out;
}

/// The registry, read as other control files are: one saved with a
/// byte-order mark read as empty, and the next registration rewrote it.
fn read_registry_file(path: &Path) -> RegistryFile
{
    return read_capped(path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
}

/// The registry a change is made to. A registry that cannot be read reads as
/// empty for lookups, but a change written from that empty registry would
/// drop every install recorded before, so an update refuses it instead.
fn read_registry_for_update(path: &Path) -> Result<RegistryFile, AppError>
{
    crate::reporting::ensure_store_replaceable::<RegistryFile>(
        path,
        MAX_CONTROL_FILE_BYTES,
        "game instance registry",
    )?;
    return Ok(read_registry_file(path));
}

fn write_registry_file(path: &Path, file: &RegistryFile) -> Result<(), AppError>
{
    before_global_state_write("instance-registry", StateWriteKind::Routine)?;
    let text = serde_json::to_string_pretty(file)
        .map_err(|err| AppError::Tool(format!("failed to serialize instance registry: {err}")))?;
    // Atomic replace: a crash mid-write must not corrupt the registry that every
    // later launch reads to find the selected install.
    write_text_atomic(path, &format!("{text}\n"))?;
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_steam_wrapper_path_resolves_to_the_game_folder_inside_it()
    {
        // Steam installs GTA IV Complete Edition one level below its wrapper
        // (`.../Grand Theft Auto IV/GTAIV/GTAIV.exe`). Discovery reports the
        // inner folder as the install root; `--install <wrapper>` returned the
        // wrapper, so plugins were planned under the wrapper (never loaded),
        // state lived in a second .sa-mod-manager, and the game was launched
        // from the wrong folder.
        let wrapper = env::temp_dir().join(format!(
            "sa-mod-manager-gta-iv-wrapper-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let inner = wrapper.join("GTAIV");
        fs::create_dir_all(&inner).fixture("create fixture");
        fs::write(inner.join("GTAIV.exe"), b"exe").fixture("write fixture");

        let resolved = resolve_instance_root(&wrapper.display().to_string()).fixture("resolve");
        assert_eq!(resolved, inner, "the wrapper resolves to the game folder inside it");
        assert_eq!(crate::game::install_root_for(&inner), inner, "the game folder is itself");
        let unrelated = wrapper.join("not-a-game");
        assert_eq!(crate::game::install_root_for(&unrelated), unrelated, "a non-install is unchanged");
        fs::remove_dir_all(&wrapper).fixture("remove fixture");
    }

    #[test]
    fn renders_registry_rows()
    {
        let instances = vec![GameInstance {
            id: "gta-iv-x".to_string(),
            adapter: "gta-iv".to_string(),
            root: "F:/Games/GTA IV".to_string(),
            display_name: "GTA IV / EFLC".to_string(),
            variants: vec!["iv-ce".to_string(), "eflc".to_string()],
            last_seen_unix: 0,
        }];
        let text = render_instances(&instances);
        assert!(text.contains("gta-iv-x"));
        assert!(text.contains("iv-ce, eflc"));
    }

    #[test]
    fn a_registry_that_cannot_be_read_is_not_updated_as_empty()
    {
        // A registry that cannot be parsed read as empty, so registering
        // the installs just found (or forgetting one) wrote that over every
        // install recorded before.
        let path = std::env::temp_dir().join(format!(
            "sa-mod-manager-instances-unreadable-{}-{}.json",
            std::process::id(),
            unix_now()
        ));
        fs::write(&path, r#"{"version":1,"instances":[{"id":"keep","adapter":"gta-sa","root":"F:/keep","display_name":"GTA San Andreas"},]}"#)
            .fixture("write damaged registry");

        let read = read_registry_for_update(&path);

        fs::remove_file(&path).fixture("remove fixture");
        assert!(read.is_err(), "an update must not start from an empty registry");
    }

    #[test]
    fn a_display_name_two_installs_share_names_neither()
    {
        // Every San Andreas install is displayed as the same game, so
        // `--install "GTA San Andreas"` with two of them silently took the
        // first: a run or an install could act on the wrong game folder.
        let install = |id: &str| GameInstance {
            id: id.to_string(),
            adapter: "gta-sa".to_string(),
            root: format!("F:/{id}"),
            display_name: "GTA San Andreas".to_string(),
            variants: Vec::new(),
            last_seen_unix: 0,
        };
        let instances = vec![install("gta-sa-a"), install("gta-sa-b")];

        let error = select_instance(&instances, "gta san andreas")
            .expect_err("two installs share the name");

        let message = error.to_string();
        assert!(message.contains("gta-sa-a") && message.contains("gta-sa-b"), "{message}");
        assert_eq!(select_instance(&instances, "gta-sa-b").fixture("by id").id, "gta-sa-b");
    }


    #[test]
    fn removing_an_instance_clears_last_used()
    {
        let mut file = RegistryFile::default();
        for id in removing_an_instance_clears_last_used_cases()
        {
            file.instances.push(GameInstance {
                id: id.to_string(),
                adapter: "gta-sa".to_string(),
                root: format!("F:/{id}"),
                display_name: id.to_string(),
                variants: Vec::new(),
                last_seen_unix: 0,
            });
        }
        file.last_used = Some("b".to_string());
        assert!(!try_remove_instance_from_registry(&mut file, "missing"));
        assert!(try_remove_instance_from_registry(&mut file, "b"));
        assert_eq!(file.instances.len(), 1);
        assert_eq!(file.last_used.as_deref(), Some("a"));
    }


    /// Cases for `removing_an_instance_clears_last_used`, declared apart from the logic that reads them.
    fn removing_an_instance_clears_last_used_cases() -> Vec<&'static str>
    {
        return vec!["a", "b"];
    }
    #[test]
    fn registry_round_trips()
    {
        let mut file = RegistryFile::default();
        file.instances.push(GameInstance {
            id: "sa-x".to_string(),
            adapter: "gta-sa".to_string(),
            root: "F:/Games/SA".to_string(),
            display_name: "GTA San Andreas".to_string(),
            variants: vec!["sa-1.0".to_string()],
            last_seen_unix: SAMPLE_LAST_SEEN,
        });
        let text = serde_json::to_string(&file).fixture("serialize registry");
        let read: RegistryFile = serde_json::from_str(&text).fixture("read registry");
        assert_eq!(read.instances.len(), 1);
        assert_eq!(read.instances.first().fixture("one instance").root, "F:/Games/SA");
        assert_eq!(read.version, 1);
    }

    #[test]
    fn discovery_roots_include_registered_installs_without_duplicates()
    {
        let instance = |id: &str, root: &str| GameInstance {
            id: id.to_string(),
            adapter: "gta-sa".to_string(),
            root: root.to_string(),
            display_name: id.to_string(),
            variants: Vec::new(),
            last_seen_unix: 1,
        };
        let instances = vec![
            instance("sa", "F:/SteamLibrary/steamapps/common/San Andreas"),
            instance("sr2", "F:/SteamLibrary/steamapps/common/Saints Row 2"),
        ];
        let roots = discovery_roots(
            Path::new("F:/SteamLibrary/steamapps/common/San Andreas"),
            &instances,
        );
        assert_eq!(
            roots.len(),
            1,
            "the shared common folder is listed once: {roots:?}"
        );
        assert!(roots.iter().any(|root| root.ends_with("common")));
    }
}
