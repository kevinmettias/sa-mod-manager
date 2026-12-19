//! Markers for the world map: progress item state joined with codec positions.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::{
    ManualMarks, ProgressLayout, ProgressReport, evaluate_progress, parse_progress_with_codecs,
};
use crate::capabilities::package_store::{PackageOutcome, load_packages, platform_package_roots};
use crate::capabilities::save_layout::{UsedPackage, parse_save_layout};
use crate::prelude::*;
use super::schema::{ImageSource, WorldMapLayout, parse_world_map};
use super::MapImage;

/// The marker's state from the progress engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MarkerState
{
    Done,
    Missing,
    Unknown,
}

/// One map marker: a progress item plus its world position when known.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct MapMarker
{
    pub package: String,
    pub category: String,
    pub item_id: String,
    pub item_name: String,
    pub state: MarkerState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub world: Option<[f64; 2]>,
}

/// The whole map model for one save and package.
#[derive(Clone, Debug)]
pub(crate) struct WorldMapModel
{
    pub package: UsedPackage,
    pub layout: WorldMapLayout,
    pub progress: ProgressReport,
    pub markers: Vec<MapMarker>,
    pub image: Option<MapImage>,
}

impl WorldMapModel
{
    /// Find one marker by package, category and item id.
    pub(crate) fn find_marker(&self, package: &str, category: &str, item: &str) -> Option<&MapMarker>
    {
        return self.markers.iter().find(|marker| {
            marker.package == package && marker.category == category && marker.item_id == item
        });
    }

    /// Per-category marker counts: total, done and missing.
    pub(crate) fn category_counts(&self) -> Vec<(&str, usize, usize, usize)>
    {
        let mut counts = Vec::new();
        for category in &self.progress.categories
        {
            let mut total = 0usize;
            let mut done = 0usize;
            let mut missing = 0usize;
            for marker in &self.markers
            {
                if marker.category != category.id
                {
                    continue;
                }
                total = total.saturating_add(1);
                if marker.state == MarkerState::Done
                {
                    done = done.saturating_add(1);
                }
                else if marker.state == MarkerState::Missing
                {
                    missing = missing.saturating_add(1);
                }
            }
            counts.push((category.id.as_str(), total, done, missing));
        }
        return counts;
    }
}

/// One world-map load request.
pub(crate) struct WorldMapLoadRequest<'a>
{
    pub path: &'a Path,
    pub bytes: &'a [u8],
    pub codecs: &'a CodecSet,
    pub install_root: &'a Path,
    pub marks: &'a ManualMarks,
}

/// Load the package world-map and progress data matching one save file.
pub(crate) fn load_world_map_model(
    request: &WorldMapLoadRequest<'_>,
) -> Result<Option<WorldMapModel>, AppError>
{
    let path = request.path;
    let bytes = request.bytes;
    let codecs = request.codecs;
    let install_root = request.install_root;
    let marks = request.marks;
    let file_name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let size = u64::try_from(bytes.len())
        .map_err(|_| AppError::Usage("save file is too large".to_string()))?;
    let roots = platform_package_roots()?;
    let packages = load_packages(&roots)?;
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if let Some(resolved) = packages.resolved(&record.id)
            && let Some(spec) = &resolved.codecs
        {
            for external in &spec.codecs
            {
                codecs.declare_external(external.id.clone());
            }
        }
        let layout_path = record.directory.join("save-layout.toml");
        if !layout_path.is_file()
        {
            continue;
        }
        let layout_text = fs::read_to_string(&layout_path)
            .map_err(|err| AppError::Usage(format!("read {}: {err}", layout_path.display())))?;
        let layout = parse_save_layout(&layout_text)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        let Some(save_format) = layout.match_file(&file_name, size) else
        {
            continue;
        };
        let progress_text = read_package_text(&record.directory.join("progress.toml"), &record.id)?;
        let progress = parse_progress_with_codecs(&progress_text, Some(codecs), Some(install_root))
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        let world_map_text = read_package_text(&record.directory.join("world-map.toml"), &record.id)?;
        let world_map = parse_world_map(&world_map_text)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        let mut annotated = save_format
            .interpret_with_codecs(bytes, codecs, install_root)
            .map_err(|err| AppError::Usage(format!("package `{}`: {err}", record.id)))?;
        let used = UsedPackage {
            id: record.id.clone(),
            version: package.version.clone(),
            content_identity: package.content_identity.clone(),
        };
        annotated.package = Some(used.clone());
        let report = evaluate_progress(&progress, &annotated, marks);
        let context = MarkerContext {
            package_id: &record.id,
            layout: &world_map,
            progress: &progress,
            report: &report,
            codecs,
            install_root,
        };
        let markers = build_markers(&context)?;
        let image = match &world_map.image
        {
            ImageSource::OwnerFile => None,
            ImageSource::Codec { codec, grid, name } =>
            {
                codecs.map_image(codec, install_root, *grid, name.as_deref())?
            }
        };
        return Ok(Some(WorldMapModel {
            package: used,
            layout: world_map,
            progress: report,
            markers,
            image,
        }));
    }
    return Ok(None);
}

fn read_package_text(path: &Path, package_id: &str) -> Result<String, AppError>
{
    if !path.is_file()
    {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        return Err(AppError::Usage(format!("package `{package_id}` has no {name}")));
    }
    return fs::read_to_string(path)
        .map_err(|err| AppError::Usage(format!("read {}: {err}", path.display())));
}

struct MarkerContext<'a>
{
    package_id: &'a str,
    layout: &'a WorldMapLayout,
    progress: &'a ProgressLayout,
    report: &'a ProgressReport,
    codecs: &'a CodecSet,
    install_root: &'a Path,
}

fn build_markers(context: &MarkerContext<'_>) -> Result<Vec<MapMarker>, AppError>
{
    let mut markers = Vec::new();
    for layer in &context.layout.layers
    {
        let Some(definition) = context
            .progress
            .categories
            .iter()
            .find(|category| category.id == layer.category)
        else
        {
            continue;
        };
        let Some(report) = context
            .report
            .categories
            .iter()
            .find(|category| category.id == layer.category)
        else
        {
            continue;
        };
        let positions = context
            .codecs
            .marker_positions(&layer.position_codec, context.install_root)?
            .unwrap_or_default();
        for (index, item) in definition.items.iter().enumerate()
        {
            let state = match report.item_states.get(index).copied().flatten()
            {
                Some(true) => MarkerState::Done,
                Some(false) => MarkerState::Missing,
                None => MarkerState::Unknown,
            };
            markers.push(MapMarker {
                package: context.package_id.to_string(),
                category: layer.category.clone(),
                item_id: item.id.clone(),
                item_name: item.name.clone(),
                state,
                world: positions.get(index).copied(),
            });
        }
    }
    return Ok(markers);
}
