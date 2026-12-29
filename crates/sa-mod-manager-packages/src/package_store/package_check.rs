//! Judging one package folder before it joins the loaded packages: everything
//! that would keep it from loading or working, and what it changes for the
//! packages that load now.

use super::capability_files::{capability_file, validate_capability_files};
use super::module_check::{ModuleCheck, check_modules};
use super::{
    PackageLocation, PackageOutcome, PackageRecord, PackageRoots, PackageSet, PackageSourceKind,
    judge_together, load_package_record, optional_string_list,
    package_content_identity, parse_dependency, parse_manifest, read_package_records, required_text,
    string_list,
};
use crate::prelude::*;
use crate::world_map::icons::IconsSpec;

/// Where a package that has a given id lies now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PackagePlace
{
    pub source: PackageSourceKind,
    pub directory: PathBuf,
    /// `None` when that package does not load.
    pub version: Option<String>,
}

impl PackagePlace
{
    pub fn of(record: &PackageRecord) -> Self
    {
        let version = match &record.outcome
        {
            PackageOutcome::Loaded(package) => Some(package.version.clone()),
            _ => None,
        };
        return Self { source: record.source, directory: record.directory.clone(), version };
    }
}

/// A package that loads now and would not load any more, with the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LostPackage
{
    pub id: String,
    pub reason: String,
}

/// The verdict on one package folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PackageCheck
{
    pub directory: PathBuf,
    /// The id, version and game its `package.toml` declares, as far as it can
    /// be read.
    pub id: Option<String>,
    pub version: Option<String>,
    pub game: Option<String>,
    /// Everything that keeps the package from loading, or part of it from
    /// working once it is loaded.
    pub reasons: Vec<String>,
    pub modules: Vec<ModuleCheck>,
    /// The package that has this id now.
    pub current: Option<PackagePlace>,
    /// The loaded packages this one would keep from loading.
    pub stops_loading: Vec<LostPackage>,
    pub content_identity: Option<String>,
}

impl PackageCheck
{
    pub fn is_accepted(&self) -> bool
    {
        return self.reasons.is_empty() && self.modules.iter().all(|module| return module.problems.is_empty());
    }
}

impl PackageOutcome
{
    /// Why the package did not load, or `None` when it did.
    pub fn refusal(&self) -> Option<String>
    {
        return match self
        {
            PackageOutcome::Loaded(_) => None,
            PackageOutcome::Rejected { reason } => Some(reason.clone()),
            PackageOutcome::Skew { package_contract, host_contract, reason } =>
            {
                let versions = format!(
                    "it is made for package contract {package_contract}, and this manager supports {host_contract}"
                );
                Some(match reason
                {
                    Some(reason) => format!("{versions}: {reason}"),
                    None => versions,
                })
            }
        };
    }
}

/// Judge the package in `directory` as the installed package with the id it
/// declares, together with the packages under `roots`. The name of the folder
/// itself is not judged: it is the id once the package is installed.
pub fn check_package(directory: &Path, roots: &PackageRoots) -> Result<PackageCheck, AppError>
{
    let mut check = PackageCheck {
        directory: directory.to_path_buf(),
        id: None,
        version: None,
        game: None,
        reasons: Vec::new(),
        modules: Vec::new(),
        current: None,
        stops_loading: Vec::new(),
        content_identity: None,
    };
    let mut location = PackageLocation {
        id: String::new(),
        source: PackageSourceKind::Installed,
        source_root: roots.installed.clone(),
        directory: directory.to_path_buf(),
    };
    let table = match parse_manifest(&location)
    {
        Ok(table) => table,
        Err(reason) =>
        {
            check.reasons.push(reason);
            return Ok(check);
        }
    };
    let declared = |key: &str| return required_text(&table, key).ok().map(str::to_string);
    check.id = declared("id");
    check.version = declared("version");
    check.game = declared("adapter");
    location.id = check.id.clone().unwrap_or_default();
    let mut records = read_package_records(roots)?;
    check.current = records.get(&location.id).map(PackagePlace::of);
    let record = load_package_record(location.clone());
    check.reasons = own_reasons(directory, &table, &record.outcome);
    if matches!(record.outcome, PackageOutcome::Skew { .. })
    {
        return Ok(check);
    }
    check.modules = check_modules(directory);
    if let PackageOutcome::Loaded(package) = &record.outcome
    {
        check.content_identity = Some(package.content_identity.clone());
        let before = judge_together(records.clone());
        records.insert(location.id.clone(), record);
        let after = judge_together(records);
        check.reasons.extend(refusal_in(&after, &location.id));
        check.stops_loading = lost_packages(&before, &after);
        check.stops_loading.retain(|lost| return lost.id != location.id);
    }
    return Ok(check);
}

fn refusal_in(packages: &PackageSet, id: &str) -> Option<String>
{
    return packages.records().iter().find(|record| return record.id == id)?.outcome.refusal();
}

/// The packages that load in `before` and not in `after`.
pub fn lost_packages(before: &PackageSet, after: &PackageSet) -> Vec<LostPackage>
{
    let is_loaded = |record: &&PackageRecord| return matches!(record.outcome, PackageOutcome::Loaded(_));
    return before
        .records()
        .iter()
        .filter(is_loaded)
        .filter_map(|record| {
            let reason = match after.records().iter().find(|other| return other.id == record.id)
            {
                Some(other) => other.outcome.refusal()?,
                None => "the package is gone".to_string(),
            };
            return Some(LostPackage { id: record.id.clone(), reason });
        })
        .collect();
}

/// The packages as they are, and as they would be without the installed
/// package `id`: the next package with that id, if there is one, takes over.
pub fn packages_without(id: &str, roots: &PackageRoots) -> Result<(PackageSet, PackageSet), AppError>
{
    let mut records = read_package_records(roots)?;
    let before = judge_together(records.clone());
    let is_in_use = records.get(id).is_some_and(|record| return record.source == PackageSourceKind::Installed);
    if is_in_use && let Some(removed) = records.remove(id)
    {
        let mut shadows = removed.shadows.into_iter();
        if let Some(next) = shadows.next()
        {
            let location = PackageLocation {
                id: id.to_string(),
                source: next.source,
                directory: next.source_root.join(id),
                source_root: next.source_root,
            };
            let mut successor = load_package_record(location);
            successor.shadows = shadows.collect();
            records.insert(id.to_string(), successor);
        }
    }
    return Ok((before, judge_together(records)));
}

/// The identity of the files in a package folder.
pub fn package_folder_identity(directory: &Path) -> Result<String, AppError>
{
    return package_content_identity(directory).map_err(AppError::Tool);
}

/// Everything wrong with the package itself. The loader stops at the first
/// problem; here every field and every file is read, so that all of them can be
/// put right at once.
fn own_reasons(directory: &Path, table: &toml::Table, outcome: &PackageOutcome) -> Vec<String>
{
    let mut reasons: Vec<String> = outcome.refusal().into_iter().collect();
    if matches!(outcome, PackageOutcome::Skew { .. })
    {
        return reasons;
    }
    let capabilities = declared_capabilities(table);
    let mut found = manifest_problems(table);
    found.extend(validate_capability_files(directory, &capabilities).err());
    for reason in found
    {
        if !reasons.contains(&reason)
        {
            reasons.push(reason);
        }
    }
    for capability in &capabilities
    {
        let Some(file) = capability_file(capability.as_str()) else
        {
            continue;
        };
        let path = directory.join(file);
        let Some(problem) = path.is_file().then(|| return read_capability(capability.as_str(), directory, &path).err()).flatten() else
        {
            continue;
        };
        let named = if problem.contains(file) { problem.clone() } else { format!("{file}: {problem}") };
        match reasons.iter_mut().find(|known| return **known == problem)
        {
            Some(known) => *known = named,
            None => reasons.push(named),
        }
    }
    return reasons;
}

fn declared_capabilities(table: &toml::Table) -> Vec<CapabilityId>
{
    return string_list(table, "capabilities")
        .unwrap_or_default()
        .iter()
        .filter_map(|text| return CapabilityId::parse(text).ok())
        .collect();
}

/// What is wrong with the fields of `package.toml`.
fn manifest_problems(table: &toml::Table) -> Vec<String>
{
    let mut problems = Vec::new();
    problems.extend(required_text(table, "id").and_then(PackageId::parse).err());
    problems.extend(required_text(table, "version").err());
    problems.extend(required_text(table, "contract").err());
    problems.extend(required_text(table, "adapter").and_then(GameId::parse).err());
    match string_list(table, "capabilities")
    {
        Ok(texts) => problems.extend(texts.iter().filter_map(|text| return CapabilityId::parse(text).err())),
        Err(problem) => problems.push(problem),
    }
    match optional_string_list(table, "depends")
    {
        Ok(texts) => problems.extend(texts.iter().filter_map(|text| return parse_dependency(text).err())),
        Err(problem) => problems.push(problem),
    }
    return problems;
}

/// Read one capability file the way the host does, for its error alone. The
/// loader leaves `save-layout`, `progress`, `story`, `world-map`, `memory` and `byte-tools` until a save, a
/// map or the memory of a game is opened, where a mistake in them shows only then.
fn read_capability(capability: &str, directory: &Path, path: &Path) -> Result<(), String>
{
    // dispatch-table: allow: the fixed capability vocabulary of the package contract, one reader each
    return match capability
    {
        "game" => super::parse_game_metadata_spec(path).map(drop),
        "readme" => super::parse_readme_spec(path).map(drop),
        "compatibility" => super::parse_compatibility_spec(path).map(drop),
        "compatibility-rules" => super::parse_compatibility_rules_file(path).map(drop),
        "hazards" => super::parse_hazards_spec(path).map(drop),
        "deployment" => super::parse_deployment_spec(path).map(drop),
        "conflicts" => super::parse_conflicts_spec(path).map(drop),
        "discovery" => super::parse_discovery_spec(path).map(drop),
        "placement" => super::parse_placement_spec(path).map(drop),
        "saves" => super::parse_saves_spec(path).map(drop),
        "components" => super::parse_components_spec(path).map(drop),
        "context-rules" => super::parse_context_rules_spec(path).map(drop),
        "dependencies" => super::parse_dependencies_spec(path).map(drop),
        "infrastructure" => super::parse_infrastructure_spec(path).map(drop),
        "variants" => super::parse_variants_spec(path).map(drop),
        "bootstrap" => super::parse_bootstrap_spec(path).map(drop),
        "diagnostics" => super::parse_diagnostics_spec(path).map(drop),
        "codecs" => super::parse_codecs_spec(directory, path).map(drop),
        "plugins" => super::parse_plugins_spec(directory, path).map(drop),
        "strategies" => super::parse_strategies_spec(path).map(drop),
        "package-shapes" => super::parse_shapes_spec(path).map(drop),
        "content-categories" => super::parse_content_categories_spec(path).map(drop),
        "load-order" => super::parse_load_order_spec(path).map(drop),
        "adopt" => super::parse_adopt_spec(path).map(drop),
        "launch" => super::parse_launch_spec(path).map(drop),
        "special-k" => super::parse_special_k_spec(path).map(drop),
        "graphics-overlays" => super::parse_graphics_overlays(path).map(drop),
        "tool-package" => super::parse_tool_package_fields(path).map(drop),
        "save-layout" => crate::save_layout::parse_save_layout(&read_text(path)?)
            .map(drop)
            .map_err(|err| return err.to_string()),
        "save-editor" => crate::save_sheet::parse_save_sheet(&read_text(path)?)
            .map(drop)
            .map_err(|err| return err.to_string()),
        "memory" => crate::memory_layout::parse_in_package(&read_text(path)?, directory).map(drop).map_err(|err| return err.to_string()),
        "byte-tools" => crate::byte_tools::parse_byte_tools(&read_text(path)?).map(drop).map_err(|err| return err.to_string()),
        "world-map" => read_world_map(directory, path),
        // Its item lists can come from a codec that needs the game folder.
        "progress" => super::parse_toml_table(path).map(drop),
        "story" => read_beside_checklist(directory, path, "story.toml", crate::progress::check_story),
        "skills" => read_beside_checklist(directory, path, "skills.toml", crate::progress::check_skills),
        "prices" => read_beside_checklist(directory, path, "prices.toml", crate::progress::check_prices),
        "achievements" => read_beside_checklist(directory, path, "achievements.toml", crate::progress::check_achievements),
        _ => Ok(()),
    };
}

/// A map's layers are categories of the package's checklist, where the file
/// alone says which there are.
fn read_world_map(directory: &Path, path: &Path) -> Result<(), String>
{
    let map = crate::world_map::schema::parse_world_map(&read_text(path)?).map_err(|err| return err.to_string())?;
    let checklist = directory.join("progress.toml");
    if !checklist.is_file()
    {
        return Ok(());
    }
    let Some(known) = crate::progress::category_ids(&read_text(&checklist)?) else
    {
        return Ok(());
    };
    let closed = map.closed.iter().flat_map(|closed| return closed.categories());
    let closed = closed.chain(map.useful_places.iter().filter_map(|places| return places.only_with.as_ref()));
    let overlays = map.territories.iter().flat_map(|spec| return &spec.categories).map(String::as_str);
    let overlays = overlays.chain(map.explored.iter().filter_map(|spec| return spec.category()));
    let named = map.layers.iter().map(|layer| return &layer.category).chain(map.symbols.keys()).chain(closed);
    let named = named.map(String::as_str).chain(overlays);
    let unknown: Vec<&str> = named.filter(|category| return !known.iter().any(|known| return known == category)).collect();
    if !unknown.is_empty()
    {
        return Err(format!("world-map.toml: `progress.toml` has no category {}", unknown.join(", ")));
    }
    if let Some(items) = crate::progress::item_keys(&read_text(&checklist)?)
    {
        let strange: Vec<&str> = map.useful_places.iter().flat_map(|places| return places.unknown_items(&items)).map(String::as_str).collect();
        if !strange.is_empty()
        {
            return Err(format!("world-map.toml: places for items that `progress.toml` does not have: {}", strange.join(", ")));
        }
    }
    return map.icons.map_or(Ok(()), |icons| return check_icons(directory, &checklist, &known, &icons));
}

/// The icons of a map stand for categories and items of the checklist, and for
/// the people of the story.
fn check_icons(directory: &Path, checklist: &Path, categories: &[String], icons: &IconsSpec) -> Result<(), String>
{
    let checklist = read_text(checklist)?;
    let items = crate::progress::item_keys(&checklist);
    let story = directory.join("story.toml");
    let story = story.is_file().then(|| return read_text(&story)).transpose()?;
    let people = story.and_then(|story| return crate::progress::story_people(&story, &checklist));
    let unknown = icons.unknown_names(categories, items.as_deref(), people.as_deref());
    return if unknown.is_empty() { Ok(()) } else { Err(format!("world-map.toml: icons for what the package does not have: {}", unknown.join(", "))) };
}

/// A story and the skills name the items of the package's checklist. Where those
/// come from the game's own files, which are not at hand here, only the form is
/// checked.
fn read_beside_checklist(
    directory: &Path,
    path: &Path,
    name: &str,
    check: fn(&str, &str) -> Result<(), crate::prelude::AppError>,
) -> Result<(), String>
{
    super::parse_toml_table(path)?;
    let checklist = directory.join("progress.toml");
    if !checklist.is_file()
    {
        return Err(format!("{name}: it needs a `progress.toml`, whose items it names"));
    }
    return check(&read_text(path)?, &read_text(&checklist)?).map_err(|err| return err.to_string());
}

fn read_text(path: &Path) -> Result<String, String>
{
    return fs::read_to_string(path).map_err(|err| return format!("read {}: {err}", path.display()));
}

#[cfg(test)]
mod tests;
