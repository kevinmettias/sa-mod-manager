//! The city or district whose boundary the map shows, as it lies on the picture.

use super::egui::{Pos2, Rect};
use super::map_panel::{MapPanelState, ShownMap};

/// The room round the marks of a place whose outline no file gives.
const FRAME_ROOM: f32 = 0.008;

/// All places are 0 to 1 on both axes of the picture.
#[derive(Debug, PartialEq)]
pub(crate) struct OutlinedArea
{
    pub(crate) name: String,
    /// The lines around it and around what is cut out of it. Each ends where it
    /// begins.
    pub(crate) lines: Vec<Vec<Pos2>>,
    /// Its ground in pieces of four corners that do not overlap.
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
    /// The place with this name and its boundary. A place that only the marks
    /// tell of gets a frame around them.
    pub(crate) fn outlined(&self, name: &str) -> Option<OutlinedArea>
    {
        let ground = self.model.ground_of(name).and_then(|ground| {
            let line = |line: &Vec<[f64; 2]>| return line.iter().map(|corner| return self.place_of(*corner)).collect::<Option<Vec<_>>>();
            let lines = ground.lines.iter().map(line).collect::<Option<Vec<_>>>()?;
            let piece = |piece: &[[f64; 2]; 4]| {
                let [one, two, three, four] = piece.map(|corner| return self.place_of(corner));
                return Some([one?, two?, three?, four?]);
            };
            let pieces = ground.pieces.iter().map(piece).collect::<Option<Vec<_>>>()?;
            return Some((lines, pieces));
        });
        let (lines, pieces) = ground.or_else(|| {
            let frame = self.part_of_district(name)?.expand(FRAME_ROOM);
            let corners = [frame.left_top(), frame.right_top(), frame.right_bottom(), frame.left_bottom()];
            let line = corners.iter().chain(corners.first()).copied().collect();
            return Some((vec![line], vec![corners]));
        })?;
        return Some(OutlinedArea { name: name.to_string(), lines, pieces });
    }
}

impl MapPanelState
{
    /// Show the boundary of the place whose name was clicked, or take it away
    /// when it is shown already.
    pub(crate) fn outline(&mut self, name: String)
    {
        let is_shown = self.outlined.as_ref().is_some_and(|area| return area.name == name);
        (self.outlined, self.area_wanted) = if is_shown { (None, None) } else { (None, Some((name, Approach::Look))) };
    }

    /// Bring the boundary of the chosen city or region onto the map, or take the
    /// one before away. What the map shows is up to the marks there.
    pub(crate) fn outline_region(&mut self, map: &ShownMap)
    {
        self.outlined = self.region.as_deref().and_then(|region| return map.outlined(region));
    }
}
