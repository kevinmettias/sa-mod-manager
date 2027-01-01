//! Asking a codec about the game's own files, and refusing an answer that is
//! not what the operation promises.

use crate::map_drawing::DrawingPart;
use crate::kept_answers::{Answer, Place, is_kept};
use crate::{ModuleCall, ModuleRun, PluginError, ReadableFolder, Surveys, execute_module, map_drawing, map_icons, map_image, module_error, world_scene};
use crate::world_scene::SurveysWanted;
use sa_mod_manager_map_drawing::MapDrawing;
use sa_mod_manager_world_scene::{PackedTexture, Shape, World};
use sa_mod_manager_plugin_contract::{CodecOperation, MODULE_CONTRACT, decode_hex, encode_hex};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// A codec a package declares, opened for one game folder.
#[derive(Clone, Debug)]
pub struct Codec<'a>
{
    /// The id asked for. A module that answers for a family sees it in the
    /// request.
    pub id: &'a str,
    pub module: &'a Path,
    /// The contract version the package states for the module.
    pub contract: &'a str,
    /// The folder the codec reads the game's files from.
    pub install_root: &'a Path,
    /// The folder for the answers that stay the same until the game's files change.
    /// Without one the module is asked every time.
    pub kept_in: Option<PathBuf>,
}

/// Where one checklist item, or one place that is no item, is in the game world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerPosition
{
    /// The checklist item's id, when the game files name the item. Without it
    /// the position's place in the list says which item it is.
    pub id: Option<String>,
    pub world: [f64; 2],
    /// How high it lies in the world, when the game files say so.
    pub height: Option<f64>,
    /// Where it ends, such as the landing of a jump.
    pub end: Option<[f64; 2]>,
    /// The number by which a save tells it from the other places of the same item.
    pub choice: Option<i64>,
    /// What the player calls this one place, and what there is to know of it.
    pub name: Option<String>,
    pub note: Option<String>,
}

/// A district of the game world: one polygon. A district in several parts has
/// as many entries of the same name.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct NamedArea
{
    pub name: String,
    /// The city, the county or the borough it is a part of, where that is said.
    #[serde(default)]
    pub region: Option<String>,
    pub outline: Vec<[f64; 2]>,
}

/// How fast a road can be driven.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RoadKind
{
    Highway,
    Street,
    /// A narrow or unpaved way: an alley, a drive, a track.
    Lane,
}

/// A piece of road from one crossing to the next.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Road
{
    /// The numbers of the crossings at its ends. Roads that meet share one.
    pub ends: [usize; 2],
    pub kind: RoadKind,
    /// It leads from its first end to its second only.
    #[serde(default)]
    pub one_way: bool,
    pub line: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The fields of the operations beside the ones every request has.
#[derive(Default, Serialize)]
struct Fields<'a>
{
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes_hex: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prefix: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    grid: Option<[usize; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    names: Option<&'a [&'a str]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    least: Option<f32>,
    /// No side of a texture has to be longer than this.
    #[serde(skip_serializing_if = "Option::is_none")]
    longest: Option<u32>,
    /// The number of the survey that is asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    survey: Option<usize>,
    /// How many surveys there are to read.
    #[serde(skip_serializing_if = "Option::is_none")]
    surveyed: Option<usize>,
}

#[derive(Serialize)]
struct Request<'a>
{
    contract: String,
    codec_id: &'a str,
    operation: &'static str,
    #[serde(flatten)]
    fields: Fields<'a>,
}

#[derive(Deserialize)]
struct SourceIdentityResponse
{
    #[serde(default)]
    identity: Option<String>,
}

#[derive(Deserialize)]
struct SaveBytesResponse
{
    #[serde(default)]
    bytes_hex: Option<String>,
}

#[derive(Deserialize)]
struct ItemNamesResponse
{
    #[serde(default)]
    items: Option<Vec<[String; 2]>>,
}

#[derive(Deserialize)]
struct MarkerPositionsResponse
{
    #[serde(default)]
    positions: Option<Vec<[f64; 2]>>,
    #[serde(default)]
    ids: Option<Vec<String>>,
    #[serde(default)]
    heights: Option<Vec<Option<f64>>>,
    #[serde(default)]
    ends: Option<Vec<Option<[f64; 2]>>>,
    #[serde(default)]
    choices: Option<Vec<Option<i64>>>,
    #[serde(default)]
    names: Option<Vec<Option<String>>>,
    #[serde(default)]
    notes: Option<Vec<Option<String>>>,
}

#[derive(Deserialize)]
struct AreasResponse
{
    #[serde(default)]
    areas: Option<Vec<NamedArea>>,
}

#[derive(Deserialize)]
struct RoadsResponse
{
    #[serde(default)]
    roads: Option<Vec<Road>>,
}

/// Read parts of an answer on several threads, and not on all of them: somebody may be playing
/// the game. They come back in the order of their numbers.
fn side_by_side<T: Send>(numbers: Range<usize>, read: impl Fn(usize) -> Result<T, PluginError> + Sync) -> Result<Vec<T>, PluginError>
{
    let next = AtomicUsize::new(numbers.start);
    let parts = Mutex::new(Vec::with_capacity(numbers.len()));
    let read_parts = || {
        // Each thread takes the next part that nobody has.
        let left = std::iter::from_fn(|| return Some(next.fetch_add(1, Ordering::Relaxed)).filter(|number| return *number < numbers.end));
        for number in left
        {
            let part = read(number);
            if part.is_err()
            {
                next.store(numbers.end, Ordering::Relaxed);
            }
            parts.lock().unwrap_or_else(PoisonError::into_inner).push((number, part));
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from).div_ceil(2).min(numbers.len());
    std::thread::scope(|scope| {
        for _ in 0..threads
        {
            scope.spawn(read_parts);
        }
    });
    let mut parts = parts.into_inner().unwrap_or_else(PoisonError::into_inner);
    parts.sort_by_key(|(number, _)| return *number);
    return parts.into_iter().map(|(_, part)| return part).collect();
}

/// The places a road has at least: where it starts and where it ends.
const LEAST_PLACES: usize = 2;

/// The corners a polygon has at least.
const LEAST_CORNERS: usize = 3;

impl Codec<'_>
{
    /// The names a file of the game gives its items, as pairs of key and name.
    ///
    /// # Errors
    ///
    /// As every operation here: when the module cannot run, refuses, or
    /// answers with something the operation does not allow.
    pub fn item_names(&self, file: &str, prefix: &str) -> Result<Option<Vec<(String, String)>>, PluginError>
    {
        let fields = Fields { file: Some(file), prefix: Some(prefix), ..Fields::default() };
        let run = self.ask(CodecOperation::ItemNames, fields)?;
        return self.item_names_in(run.text());
    }

    /// A value that changes when the files the codec reads change.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn source_identity(&self, grid: Option<[usize; 2]>, name: Option<&str>)
    -> Result<Option<String>, PluginError>
    {
        let run = self.ask(CodecOperation::SourceIdentity, Fields { grid, name, ..Fields::default() })?;
        let response: SourceIdentityResponse = self.read(CodecOperation::SourceIdentity, run.text())?;
        return Ok(response.identity);
    }

    /// The game's map.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn map_image(&self, grid: Option<[usize; 2]>, name: Option<&str>)
    -> Result<Option<MapImage>, PluginError>
    {
        let run = self.ask(CodecOperation::MapImage, Fields { grid, name, ..Fields::default() })?;
        return map_image::decode_response(run.text(), Some(run.memory()))
            .map_err(|reason| return self.invalid(CodecOperation::MapImage, reason));
    }

    /// The game's map as shapes. A map in several parts is read on several threads, and
    /// not on all of them: somebody may be playing the game.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn map_drawing(&self) -> Result<Option<MapDrawing>, PluginError>
    {
        let first = self.drawing_part(None)?;
        let others = side_by_side(1..first.parts, |part| return self.drawing_part(Some(part)))?;
        let parts: Vec<MapDrawing> = first.drawing.into_iter().chain(others.into_iter().filter_map(|part| return part.drawing)).collect();
        return Ok((!parts.is_empty()).then(|| return MapDrawing::joined(parts)));
    }

    /// One part of the map, the first one without a number.
    fn drawing_part(&self, part: Option<usize>) -> Result<DrawingPart, PluginError>
    {
        let run = self.ask(CodecOperation::MapDrawing, Fields { part, ..Fields::default() })?;
        return map_drawing::decode_response(run.text(), run.memory()).map_err(|reason| return self.invalid(CodecOperation::MapDrawing, reason));
    }

    /// What stands where in the game's world. A module that has to look through the files of a
    /// game for it is asked about each of them first, and about several at a time.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn world(&self) -> Result<Option<World>, PluginError>
    {
        let invalid = |reason: String| return self.invalid(CodecOperation::World, reason);
        let first = self.ask(CodecOperation::World, Fields::default())?;
        let run = match world_scene::surveys_wanted(first.text()).map_err(invalid)?
        {
            None => first,
            Some(wanted) =>
            {
                let surveys = Arc::new(side_by_side(0..wanted.count, |number| return self.survey(&wanted, number))?);
                let (_, input) = self.request(CodecOperation::World, Fields { surveyed: Some(wanted.count), ..Fields::default() })?;
                Answer::Run(self.run(CodecOperation::World, &input, Some(&surveys))?)
            }
        };
        return world_scene::decode_world(run.text(), run.memory()).map_err(|reason| return self.invalid(CodecOperation::World, reason));
    }

    /// The shapes of the world that these texts of its models name, in their order.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn world_shapes(&self, names: &[&str], least: f32) -> Result<Option<Vec<Shape>>, PluginError>
    {
        let least = Some(least).filter(|least| return *least > 0.0);
        let run = self.ask(CodecOperation::WorldShapes, Fields { names: Some(names), least, ..Fields::default() })?;
        return world_scene::decode_shapes(run.text(), run.memory(), names.len()).map_err(|reason| return self.invalid(CodecOperation::WorldShapes, reason));
    }

    /// The textures of the world that these texts of its models name, in their order. Where a
    /// smaller size of one is enough, `longest` says how long its sides may be.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn world_textures(&self, names: &[&str], longest: Option<u32>) -> Result<Option<Vec<Vec<PackedTexture>>>, PluginError>
    {
        let run = self.ask(CodecOperation::WorldTextures, Fields { names: Some(names), longest, ..Fields::default() })?;
        return world_scene::decode_textures(run.text(), run.memory(), names.len()).map_err(|reason| return self.invalid(CodecOperation::WorldTextures, reason));
    }

    /// The marks the game puts on its map, by the names of their textures: those
    /// of `names` that it has, or all of them.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn map_icons(&self, names: Option<&[&str]>) -> Result<Option<BTreeMap<String, MapImage>>, PluginError>
    {
        let run = self.ask(CodecOperation::MapIcons, Fields { names, ..Fields::default() })?;
        return map_icons::decode_response(run.text(), names, Some(run.memory()))
            .map_err(|reason| return self.invalid(CodecOperation::MapIcons, reason));
    }

    /// The plain bytes of a save the game encrypts or packs.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn decrypt_save(&self, bytes: &[u8]) -> Result<Option<Vec<u8>>, PluginError>
    {
        return self.convert_save(CodecOperation::DecryptSave, bytes);
    }

    /// What [`Self::decrypt_save`] returned, with values changed in place, as a
    /// save file again.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn encrypt_save(&self, bytes: &[u8]) -> Result<Option<Vec<u8>>, PluginError>
    {
        return self.convert_save(CodecOperation::EncryptSave, bytes);
    }

    /// Where the items of a checklist are.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn marker_positions(&self) -> Result<Option<Vec<MarkerPosition>>, PluginError>
    {
        let run = self.ask(CodecOperation::MarkerPositions, Fields::default())?;
        return self.marker_positions_in(run.text());
    }

    /// The named districts of the game's world.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn areas(&self) -> Result<Option<Vec<NamedArea>>, PluginError>
    {
        let run = self.ask(CodecOperation::Areas, Fields::default())?;
        return self.areas_in(run.text());
    }

    /// The roads of the game's world.
    ///
    /// # Errors
    ///
    /// See [`Self::item_names`].
    pub fn roads(&self) -> Result<Option<Vec<Road>>, PluginError>
    {
        let run = self.ask(CodecOperation::Roads, Fields::default())?;
        return self.roads_in(run.text());
    }

    fn convert_save(&self, operation: CodecOperation, bytes: &[u8]) -> Result<Option<Vec<u8>>, PluginError>
    {
        let run = self.ask(operation, Fields { bytes_hex: Some(encode_hex(bytes)), ..Fields::default() })?;
        let response: SaveBytesResponse = self.read(operation, run.text())?;
        return response
            .bytes_hex
            .map(|text| {
                return decode_hex(&text)
                    .map_err(|reason| return self.invalid(operation, format!("invalid bytes_hex: {reason}")));
            })
            .transpose();
    }

    /// What the module finds in one of the files it has to look through. It is made again only
    /// for another file, or when the module says that it would make another one.
    fn survey(&self, wanted: &SurveysWanted, number: usize) -> Result<Vec<u8>, PluginError>
    {
        let invalid = |reason: String| return self.invalid(CodecOperation::World, reason);
        let place = self.kept_in.as_deref().map(|kept_in| return Place::of_survey(kept_in, (self.id, &wanted.form), number));
        let folder = ReadableFolder::plain(self.install_root);
        if let Some(kept) = place.as_ref().and_then(|place| return place.read(folder))
        {
            let kept = Answer::Kept(kept);
            return world_scene::decode_survey(kept.text(), kept.memory()).map_err(invalid);
        }
        let (_, input) = self.request(CodecOperation::World, Fields { survey: Some(number), ..Fields::default() })?;
        let run = self.run(CodecOperation::World, &input, None)?;
        let survey = world_scene::decode_survey(&run.text, run.memory()).map_err(invalid)?;
        if let Some(place) = place
        {
            place.keep(&run);
        }
        return Ok(survey);
    }

    /// The text of a request, with the label for messages about it.
    fn request(&self, operation: CodecOperation, fields: Fields<'_>) -> Result<(String, String), PluginError>
    {
        let request = Request {
            contract: MODULE_CONTRACT.to_string(),
            codec_id: self.id,
            operation: operation.id(),
            fields,
        };
        let label = self.label();
        let input = serde_json::to_string(&request)
            .map_err(|reason| return module_error(&label, format!("cannot encode request: {reason}")))?;
        return Ok((label, input));
    }

    fn run(&self, operation: CodecOperation, input: &str, surveys: Option<&Surveys>) -> Result<ModuleRun, PluginError>
    {
        let call = ModuleCall { label: &self.label(), operation: operation.id(), folder: ReadableFolder::plain(self.install_root), input, surveys };
        return execute_module(self.module, self.contract, call);
    }

    fn ask(&self, operation: CodecOperation, fields: Fields<'_>) -> Result<Answer, PluginError>
    {
        let (_, input) = self.request(operation, fields)?;
        let folder = ReadableFolder::plain(self.install_root);
        let place = self.kept_in.as_deref().filter(|_| return is_kept(operation));
        let place = place.and_then(|kept_in| return Place::of(kept_in, (self.module, self.contract), (self.id, operation), &input));
        if let Some(kept) = place.as_ref().and_then(|place| return place.read(folder))
        {
            return Ok(Answer::Kept(kept));
        }
        let run = self.run(operation, &input, None)?;
        if let Some(place) = place
        {
            place.keep(&run);
        }
        return Ok(Answer::Run(run));
    }

    fn label(&self) -> String
    {
        return format!("codec `{}`", self.id);
    }

    fn invalid(&self, operation: CodecOperation, reason: impl std::fmt::Display) -> PluginError
    {
        return module_error(&self.label(), format!("`{operation}` returned an invalid response: {reason}"));
    }

    fn read<'text, T: Deserialize<'text>>(&self, operation: CodecOperation, text: &'text str)
    -> Result<T, PluginError>
    {
        return serde_json::from_str(text).map_err(|reason| return self.invalid(operation, reason));
    }

    fn item_names_in(&self, text: &str) -> Result<Option<Vec<(String, String)>>, PluginError>
    {
        let response: ItemNamesResponse = self.read(CodecOperation::ItemNames, text)?;
        return Ok(response
            .items
            .map(|items| return items.into_iter().map(|[key, name]| return (key, name)).collect()));
    }

    fn marker_positions_in(&self, text: &str) -> Result<Option<Vec<MarkerPosition>>, PluginError>
    {
        let refuse = |reason: &str| return self.invalid(CodecOperation::MarkerPositions, reason);
        let response: MarkerPositionsResponse = self.read(CodecOperation::MarkerPositions, text)?;
        let Some(positions) = response.positions else
        {
            return Ok(None);
        };
        if positions.is_empty()
        {
            return Err(refuse("the codec found no positions and gave no reason"));
        }
        let ends = response.ends.unwrap_or_else(|| return vec![None; positions.len()]);
        if ends.len() != positions.len()
        {
            return Err(refuse(&format!("{} ends do not fit {} positions", ends.len(), positions.len())));
        }
        let heights = response.heights.unwrap_or_else(|| return vec![None; positions.len()]);
        if heights.len() != positions.len()
        {
            return Err(refuse(&format!("{} heights do not fit {} positions", heights.len(), positions.len())));
        }
        if positions.iter().chain(ends.iter().flatten()).flatten().chain(heights.iter().flatten()).any(|value| return !value.is_finite())
        {
            return Err(refuse("positions must be finite numbers"));
        }
        let ids: Vec<Option<String>> = match response.ids
        {
            None => vec![None; positions.len()],
            Some(ids) if ids.len() == positions.len() => ids.into_iter().map(Some).collect(),
            Some(ids) =>
            {
                return Err(refuse(&format!("{} ids do not fit {} positions", ids.len(), positions.len())));
            }
        };
        let has_choices = response.choices.is_some();
        let choices = response.choices.unwrap_or_else(|| return vec![None; positions.len()]);
        if choices.len() != positions.len()
        {
            return Err(refuse(&format!("{} choices do not fit {} positions", choices.len(), positions.len())));
        }
        let names = self.texts_of("names", response.names, positions.len())?;
        let notes = self.texts_of("notes", response.notes, positions.len())?;
        let mut chosen = BTreeSet::new();
        for (id, choice) in ids.iter().zip(&choices).filter(|_| return has_choices)
        {
            let Some(id) = id else
            {
                return Err(refuse("choices need ids, which say whose places they are"));
            };
            if !chosen.insert((id, choice))
            {
                let which = choice.map_or_else(|| return "a place without a number".to_string(), |choice| return format!("number {choice}"));
                return Err(refuse(&format!("`{id}` has {which} twice")));
            }
        }
        return Ok(Some(
            ids.into_iter()
                .zip(positions.into_iter().zip(heights))
                .zip(ends)
                .zip(choices)
                .zip(names.into_iter().zip(notes))
                .map(|((((id, (world, height)), end), choice), (name, note))| return MarkerPosition { id, world, height, end, choice, name, note })
                .collect(),
        ));
    }

    /// A text for each position, or for none.
    fn texts_of(&self, what: &str, texts: Option<Vec<Option<String>>>, positions: usize) -> Result<Vec<Option<String>>, PluginError>
    {
        let texts = texts.unwrap_or_else(|| return vec![None; positions]);
        if texts.len() != positions
        {
            return Err(self.invalid(CodecOperation::MarkerPositions, &format!("{} {what} do not fit {positions} positions", texts.len())));
        }
        if texts.iter().flatten().any(|text| return text.trim().is_empty())
        {
            return Err(self.invalid(CodecOperation::MarkerPositions, &format!("one of the {what} is empty")));
        }
        return Ok(texts);
    }

    fn areas_in(&self, text: &str) -> Result<Option<Vec<NamedArea>>, PluginError>
    {
        let refuse = |reason: &str| return self.invalid(CodecOperation::Areas, reason);
        let response: AreasResponse = self.read(CodecOperation::Areas, text)?;
        let Some(areas) = response.areas else
        {
            return Ok(None);
        };
        if areas.is_empty()
        {
            return Err(refuse("the codec found no areas and gave no reason"));
        }
        for area in &areas
        {
            if area.name.trim().is_empty()
            {
                return Err(refuse("an area has no name"));
            }
            if area.region.as_deref().is_some_and(|region| return region.trim().is_empty())
            {
                return Err(refuse(&format!("the region of `{}` has no name", area.name)));
            }
            if area.outline.len() < LEAST_CORNERS
                || area.outline.iter().flatten().any(|value| return !value.is_finite())
            {
                return Err(refuse(&format!("the outline of `{}` is no polygon", area.name)));
            }
        }
        return Ok(Some(areas));
    }

    fn roads_in(&self, text: &str) -> Result<Option<Vec<Road>>, PluginError>
    {
        let refuse = |reason: &str| return self.invalid(CodecOperation::Roads, reason);
        let response: RoadsResponse = self.read(CodecOperation::Roads, text)?;
        let Some(roads) = response.roads else
        {
            return Ok(None);
        };
        if roads.is_empty()
        {
            return Err(refuse("the codec found no roads and gave no reason"));
        }
        for road in &roads
        {
            if road.line.len() < LEAST_PLACES || road.line.iter().flatten().any(|value| return !value.is_finite())
            {
                let [from, to] = road.ends;
                return Err(refuse(&format!("the road from {from} to {to} is no line")));
            }
        }
        return Ok(Some(roads));
    }
}

#[cfg(test)]
mod tests;
