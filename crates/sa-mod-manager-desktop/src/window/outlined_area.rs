//! The cities and districts whose boundaries the map shows, as they lie on the
//! picture.

use super::coast::outline_ashore;
use super::egui::{Pos2, Rect};
use super::map_panel::{MapPanelState, ShownMap};
use std::sync::Arc;

/// The room round the marks of a place whose outline no file gives.
const FRAME_ROOM: f32 = 0.008;

/// All places are 0 to 1 on both axes of the picture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OutlinedArea
{
    pub(crate) name: String,
    /// A city, a county or a borough, and no part of one.
    pub(crate) is_region: bool,
    /// The lines around it and around what is cut out of it. Each ends where it
    /// begins.
    pub(crate) lines: Vec<Vec<Pos2>>,
    /// Its ground in pieces of four corners that do not overlap. Of a triangle the last
    /// one is there twice.
    pub(crate) pieces: Vec<[Pos2; 4]>,
}

/// How the map comes to a place that is outlined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Approach
{
    /// It fills the map, however much of it was in sight.
    Go,
    /// The map stays as it is, unless a part of the place is out of sight.
    Look,
}

impl OutlinedArea
{
    /// The part of the picture it is on.
    pub(crate) fn part(&self) -> Rect
    {
        return self.lines.iter().flatten().fold(Rect::NOTHING, |part, corner| return part.union(Rect::from_min_max(*corner, *corner)));
    }
}

impl ShownMap
{
    /// The place with this name and its boundary, which is the coast where the game's
    /// own goes out over the water. A place that only the marks tell of gets a frame
    /// around them.
    pub(crate) fn outlined(&self, name: &str) -> Option<OutlinedArea>
    {
        if let Some(area) = self.boundaries().iter().find(|area| return area.name == name)
        {
            return Some(area.clone());
        }
        let ground = self.model.ground_of(name).and_then(|ground| {
            let line = |line: &Vec<[f64; 2]>| return line.iter().map(|corner| return self.place_of(*corner)).collect::<Option<Vec<_>>>();
            let lines = ground.lines.iter().map(line).collect::<Option<Vec<_>>>()?;
            let piece = |piece: &[[f64; 2]; 4]| {
                let [one, two, three, four] = piece.map(|corner| return self.place_of(corner));
                return Some([one?, two?, three?, four?]);
            };
            let pieces = ground.pieces.iter().map(piece).collect::<Option<Vec<_>>>()?;
            let coast = self.picture.as_ref().and_then(|picture| return picture.coast());
            let Some((ashore, triangles)) = coast.and_then(|coast| return outline_ashore(coast, &lines)) else
            {
                return Some((lines, pieces));
            };
            let closed = |mut line: Vec<Pos2>| {
                line.extend(line.first().copied());
                return line;
            };
            let pieces = triangles.into_iter().map(|[one, two, three]| return [one, two, three, three]).collect();
            return Some((ashore.into_iter().map(closed).collect(), pieces));
        });
        let (lines, pieces) = ground.or_else(|| {
            let frame = self.part_of_district(name)?.expand(FRAME_ROOM);
            let corners = [frame.left_top(), frame.right_top(), frame.right_bottom(), frame.left_bottom()];
            let line = corners.iter().chain(corners.first()).copied().collect();
            return Some((vec![line], vec![corners]));
        })?;
        let is_region = self.districts.iter().any(|district| return district.is_region && district.name == name);
        return Some(OutlinedArea { name: name.to_string(), is_region, lines, pieces });
    }

    /// The boundaries of everything that has a name on the map, the regions first.
    /// There are none until [`Self::find_boundaries`] is through.
    pub(crate) fn boundaries(&self) -> &[OutlinedArea]
    {
        return self.all_boundaries.get().map_or(&[], Vec::as_slice);
    }

    pub(crate) fn has_all_boundaries(&self) -> bool
    {
        return self.all_boundaries.get().is_some();
    }

    /// Work out all boundaries beside the window: those of a large map take longer
    /// than a frame may.
    pub(super) fn find_boundaries(map: &Arc<Self>)
    {
        if map.has_all_boundaries()
        {
            return;
        }
        let map = Arc::clone(map);
        std::thread::spawn(move || {
            let all = map.districts.iter().filter_map(|district| return map.outlined(&district.name)).collect();
            // Only a second search of the same map would have been faster.
            let _ = map.all_boundaries.set(all);
        });
    }
}

impl MapPanelState
{
    /// Show the boundary of the place whose name was clicked and no other, or take
    /// it away when that is so already.
    pub(crate) fn outline(&mut self, name: String)
    {
        let is_shown = self.outlined.iter().map(|area| return &area.name).eq([&name]);
        self.outlined.clear();
        self.area_wanted = (!is_shown).then(|| return (vec![name], Approach::Look));
    }

    /// Show the boundary of this place beside those that are shown, or take it out
    /// from among them. The map stays where it is.
    pub(crate) fn outline_too(&mut self, map: &ShownMap, name: &str)
    {
        self.notice = None;
        if let Some(index) = self.outlined.iter().position(|area| return area.name == name)
        {
            self.outlined.remove(index);
            return;
        }
        match map.outlined(name)
        {
            Some(area) => self.outlined.push(area),
            None => self.notice = Some(format!("{name} has no place on the map.")),
        }
    }

    /// Show the boundaries of these places as soon as the map is there, all in view.
    pub(crate) fn outline_all(&mut self, names: Vec<String>)
    {
        self.outlined.clear();
        self.area_wanted = Some((names, Approach::Go));
    }

    /// Bring the boundary of the chosen city or region onto the map, or take the
    /// one before away. What the map shows is up to the marks there.
    pub(crate) fn outline_region(&mut self, map: &ShownMap)
    {
        self.outlined = self.region.as_deref().and_then(|region| return map.outlined(region)).into_iter().collect();
    }
}
