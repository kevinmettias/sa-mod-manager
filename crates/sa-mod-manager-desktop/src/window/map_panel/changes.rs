//! What was done between two saves, as the map marks it: with every newer save
//! that comes while the map is shown, and against an earlier one when somebody
//! asks for that.

use eframe::egui;
use super::{BTreeSet, MARKER_ZOOM, MapPanelState, MarkerKey, ShownMap};
use super::super::save_since::SinceBefore;
use crate::capabilities::progress::{ChangedItem, ItemSteps, MovedItem};
use crate::capabilities::world_map::{MapMarker, MarkerState};
use crate::workspace::SessionProgress;

/// What a save can have done with a marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum News
{
    Done,
    /// There is more of it than the `was` of the earlier save, and some is left.
    Further { was: Option<usize> },
    /// It can be done now and could not before.
    Opened,
}

/// Something that a save changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Change
{
    /// The marker by its number in the model.
    pub(crate) marker: usize,
    pub(crate) news: News,
}

impl MapChanges
{
    /// The markers that changed, in the order they are kept.
    pub(crate) fn shown_markers(&self) -> impl Iterator<Item = usize> + '_
    {
        return self.shown.iter().map(|change| return change.marker);
    }
}

/// Something that was done or is further along, with its name and that of its kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NamedItem
{
    key: MarkerKey,
    pub(crate) name: String,
    pub(crate) category: String,
    /// How much more of it there is, `0 \u{2192} 11`, where it is not done.
    pub(crate) gained: Option<String>,
}

impl NamedItem
{
    fn done(item: &ChangedItem) -> Self
    {
        let key = MarkerKey { category: item.category_id.clone(), item: item.id.clone() };
        return Self { key, name: item.name.clone(), category: item.category.clone(), gained: None };
    }

    fn further(item: &MovedItem) -> Self
    {
        let key = MarkerKey { category: item.category_id.clone(), item: item.id.clone() };
        return Self { key, name: item.name.clone(), category: item.category.clone(), gained: Some(item.in_words()) };
    }
}

/// All of what was done and is further along by its name, what was done first.
fn by_name<'a>(done: impl Iterator<Item = &'a ChangedItem>, further: impl Iterator<Item = &'a MovedItem>) -> Vec<NamedItem>
{
    return done.map(NamedItem::done).chain(further.map(NamedItem::further)).collect();
}

/// The markers of what was done.
fn keys_of(named: &[NamedItem]) -> Vec<MarkerKey>
{
    return named.iter().filter(|item| return item.gained.is_none()).map(|item| return item.key.clone()).collect();
}

/// What changed between an earlier save and the one that is shown.
#[derive(Clone, Debug, Default)]
pub(crate) struct MapChanges
{
    done: Vec<MarkerKey>,
    /// What is further along, with how much of it the earlier save had.
    further: Vec<(MarkerKey, Option<usize>)>,
    opened: Vec<MarkerKey>,
    /// What came last of all that was done or is further along.
    latest: Vec<MarkerKey>,
    /// When the earlier save was written, where somebody chose to compare with that
    /// one. Without it these are the saves that came while the map was shown.
    pub(crate) since: Option<u64>,
    /// More than one save came since somebody last closed this.
    pub(crate) is_of_several: bool,
    /// The running game has done it, and no save has it yet.
    pub(crate) is_unsaved: bool,
    /// The game's own percentage, before and after.
    pub(crate) percent: Option<(String, String)>,
    /// All of it by its name, where the two saves are more than two maps.
    named: Vec<NamedItem>,
    /// How far something was after a time of playing; it may be further by now.
    steps_then: Vec<(MarkerKey, ItemSteps)>,
    /// It is what one time of playing brought, whatever became of that later.
    pub(crate) is_of_session: bool,
    /// Those of them that this map has, what was done first.
    shown: Vec<Change>,
    /// What has no marker on this map.
    elsewhere: Vec<NamedItem>,
    /// It is about a save that the map still reads.
    is_ahead: bool,
}

impl MapChanges
{
    /// What the save of `now` has done that the one of `then` had not. Nothing when
    /// it did nothing, or belongs to another playthrough.
    fn between(then: &ShownMap, now: &ShownMap) -> Option<Self>
    {
        let mut done = Vec::new();
        let mut further = Vec::new();
        let [mut undone, mut less]: [usize; 2] = [0, 0];
        for (marker, before) in in_both(then, now)
        {
            // What the user ticks is no news to them.
            if now.model.progress.is_marked_by_hand(&marker.category, &marker.item_id)
            {
                continue;
            }
            match (before.state, marker.state)
            {
                (MarkerState::Missing, MarkerState::Done) => done.push(MarkerKey::of(marker)),
                (MarkerState::Done, MarkerState::Missing) => undone = undone.saturating_add(1),
                (MarkerState::Missing, MarkerState::Missing) =>
                {
                    match now.model.progress.moved_since(&then.model.progress, &marker.category, &marker.item_id)
                    {
                        Some((was, steps)) if was.is_none_or(|was| return steps.done > was) => further.push((MarkerKey::of(marker), was)),
                        Some(_) => less = less.saturating_add(1),
                        None => {}
                    }
                }
                _ => {}
            }
        }
        let is_undone = undone > 0 && done.len() <= undone;
        if is_undone || (done.is_empty() && further.len() <= less)
        {
            return None;
        }
        let opened = match (&then.model.progress.story, &now.model.progress.story)
        {
            (Some(then), Some(now)) => now.opened_since(then),
            _ => Vec::new(),
        };
        return Some(Self {
            latest: done.iter().chain(further.iter().map(|(key, _)| return key)).cloned().collect(),
            done,
            further,
            opened: opened.into_iter().map(|item| return MarkerKey { category: item.category_id, item: item.id }).collect(),
            percent: then.model.progress.game_percent_text().zip(now.model.progress.game_percent_text()),
            is_unsaved: is_ahead_of_save(now),
            ..Self::default()
        });
    }

    /// The same between two saves that the checklist has compared.
    pub(crate) fn of_saves(since: &SinceBefore) -> Self
    {
        let further = || return since.moved.iter().filter(|item| return item.has_more());
        let named = by_name(since.items.iter().filter(|item| return item.is_done), further());
        return Self {
            done: keys_of(&named),
            named,
            further: further().map(|item| return (MarkerKey { category: item.category_id.clone(), item: item.id.clone() }, item.was)).collect(),
            opened: since.opened.iter().map(|item| return MarkerKey { category: item.category_id.clone(), item: item.id.clone() }).collect(),
            since: Some(since.written_unix),
            percent: since.game_percent.clone(),
            ..Self::default()
        };
    }

    /// What one time of playing brought.
    pub(super) fn of_session(session: &SessionProgress) -> Self
    {
        let named = by_name(session.done(), session.moved.iter());
        let key = |category: &String, item: &String| return MarkerKey { category: category.clone(), item: item.clone() };
        return Self {
            done: keys_of(&named),
            named,
            further: session.moved.iter().map(|item| return (key(&item.category_id, &item.id), item.was)).collect(),
            steps_then: session.moved.iter().map(|item| return (key(&item.category_id, &item.id), item.now.clone())).collect(),
            is_of_session: true,
            is_ahead: true,
            ..Self::default()
        };
    }

    /// Add what a save before this one did, that nobody has closed yet.
    fn after(mut self, earlier: Self) -> Self
    {
        for (known, older) in [(&mut self.done, earlier.done), (&mut self.opened, earlier.opened)]
        {
            let older: Vec<MarkerKey> = older.into_iter().filter(|key| return !known.contains(key)).collect();
            known.extend(older);
        }
        for (key, was) in earlier.further
        {
            match self.further.iter_mut().find(|(known, _)| return *known == key)
            {
                Some((_, from)) => *from = was,
                None => self.further.push((key, was)),
            }
        }
        self.since = earlier.since;
        self.is_of_several = true;
        self.percent = match (earlier.percent, self.percent)
        {
            (Some((before, _)), Some((_, after))) => Some((before, after)),
            (earlier, later) => later.or(earlier),
        };
        return self;
    }

    /// Find them on this map, as they are in its save.
    fn find(&mut self, map: &ShownMap)
    {
        let done = self.done.iter().map(|key| return (key, News::Done));
        let further = self.further.iter().map(|(key, was)| return (key, News::Further { was: *was }));
        let opened = self.opened.iter().map(|key| return (key, News::Opened));
        let on_map = done.chain(further).chain(opened).filter_map(|(key, news)| {
            let (marker, found) = map.model.markers.iter().enumerate().find(|(_, marker)| return key.is(marker))?;
            return (self.is_of_session || is_still_so(map, found, news)).then_some(Change { marker, news });
        });
        let mut seen = BTreeSet::new();
        self.shown = on_map.filter(|change| return seen.insert(change.marker)).collect();
        let is_elsewhere = |item: &&NamedItem| return !map.model.markers.iter().any(|marker| return item.key.is(marker));
        self.elsewhere = self.named.iter().filter(is_elsewhere).cloned().collect();
    }

    /// For a picture: as if the running game had done one of this category just now, the last
    /// one in the list that is done.
    pub(crate) fn posed(map: &ShownMap, category: &str) -> Option<Self>
    {
        let is_it = |marker: &MapMarker| return marker.category == category && marker.state == MarkerState::Done && marker.world.is_some();
        let index = map.model.markers.iter().rposition(is_it)?;
        let key = MarkerKey::of(map.model.markers.get(index)?);
        let shown = vec![Change { marker: index, news: News::Done }];
        return Some(Self { latest: vec![key.clone()], done: vec![key], shown, is_unsaved: true, ..Self::default() });
    }

    /// A save that did all of these markers of the map.
    #[cfg(test)]
    pub(crate) fn sample(map: &ShownMap, done: &[usize]) -> Self
    {
        let shown = done.iter().map(|marker| return Change { marker: *marker, news: News::Done }).collect();
        let keys = done.iter().filter_map(|marker| return map.model.markers.get(*marker)).map(MarkerKey::of).collect();
        return Self { done: keys, shown, ..Self::default() };
    }

    /// A save after which there is more of this marker.
    #[cfg(test)]
    pub(crate) fn sample_further(map: &ShownMap, (marker, was): (usize, usize)) -> Self
    {
        let keys = map.model.markers.get(marker).map(|marker| return (MarkerKey::of(marker), Some(was)));
        return Self { further: keys.into_iter().collect(), shown: vec![Change { marker, news: News::Further { was: Some(was) } }], ..Self::default() };
    }

    /// The markers of what came last, by their numbers in the model.
    pub(crate) fn latest(&self, map: &ShownMap) -> Vec<usize>
    {
        let is_it = |marker: &MapMarker, key: &MarkerKey| return marker.item_id == key.item && marker.category == key.category;
        return self.latest.iter().filter_map(|key| return map.model.markers.iter().position(|marker| return is_it(marker, key))).collect();
    }

    pub(crate) fn all(&self) -> &[Change]
    {
        return &self.shown;
    }

    pub(crate) fn elsewhere(&self) -> &[NamedItem]
    {
        return &self.elsewhere;
    }

    /// How far the marker was with this: after that time of playing, or in the shown save.
    pub(crate) fn steps_of<'a>(&'a self, map: &'a ShownMap, marker: &MapMarker) -> Option<&'a ItemSteps>
    {
        let then = self.steps_then.iter().find(|(key, _)| return key.is(marker)).map(|(_, steps)| return steps);
        return then.or_else(|| return map.model.progress.steps_of(&marker.category, &marker.item_id));
    }

    /// How many were done, are further along, and opened.
    pub(crate) fn counts(&self) -> [usize; 3]
    {
        let count = |is_it: fn(News) -> bool| return self.shown.iter().filter(|change| return is_it(change.news)).count();
        let further = self.elsewhere.iter().filter(|item| return item.gained.is_some()).count();
        let done = self.elsewhere.len().saturating_sub(further);
        return [
            count(|news| return news == News::Done).saturating_add(done),
            count(|news| return matches!(news, News::Further { .. })).saturating_add(further),
            count(|news| return news == News::Opened),
        ];
    }
}

fn is_still_so(map: &ShownMap, marker: &MapMarker, news: News) -> bool
{
    return match news
    {
        News::Done => marker.state == MarkerState::Done,
        News::Further { was } =>
        {
            let steps = map.model.progress.steps_of(&marker.category, &marker.item_id);
            marker.state == MarkerState::Missing && steps.is_some_and(|steps| return was.is_none_or(|was| return steps.done > was))
        }
        News::Opened => marker.can_be_done_now(),
    };
}

/// The markers of the later map with what they were on the earlier one. The same
/// package lists them in the same places.
fn in_both<'m>(then: &'m ShownMap, now: &'m ShownMap) -> impl Iterator<Item = (&'m MapMarker, &'m MapMarker)>
{
    return now.model.markers.iter().enumerate().filter_map(|(index, marker)| {
        let is_it = |old: &&MapMarker| return old.item_id == marker.item_id && old.category == marker.category;
        let before = then.model.markers.get(index).filter(is_it).or_else(|| return then.model.markers.iter().find(is_it))?;
        return Some((marker, before));
    });
}

/// Whether the later map is of a newer save of what the earlier one shows: the
/// one that is followed, or the same file that the user picked.
fn goes_on(then: &ShownMap, now: &ShownMap) -> bool
{
    let is_followed = !then.save.is_picked && !now.save.is_picked;
    return then.files_root == now.files_root && (is_followed || then.save.place == now.save.place);
}

/// Whether the running game has done more than its save.
fn is_ahead_of_save(map: &ShownMap) -> bool
{
    return map.model.beside_save.is_some_and(|beside| return beside.not_saved > 0);
}

impl MapPanelState
{
    /// Show something as just picked up, when a picture of the window asks for that.
    pub(crate) fn pose_pickup(&mut self, map: &ShownMap)
    {
        if let Some(category) = self.picked_wanted.take()
        {
            self.changes = MapChanges::posed(map, &category);
        }
    }

    /// See what the save of `map` did since the one that was shown before.
    /// `is_same_profile` tells whether both are of one profile.
    pub(super) fn take_changes(&mut self, map: &ShownMap, is_same_profile: bool)
    {
        // After a wish to read all files again only the map on the screen is left.
        let before = self.last_read.clone().or_else(|| return self.map.clone());
        let before = before.filter(|before| return is_same_profile && goes_on(before, map));
        if self.session.is_some()
        {
            // The news belongs to a time of playing, and is told with that.
            if before.is_some_and(|before| return MapChanges::between(&before, map).is_some())
            {
                self.expect_newer_session();
            }
            self.settle_changes(map);
            return;
        }
        let open = self.changes.take();
        self.changes = match before
        {
            Some(before) => match (MapChanges::between(&before, map), open)
            {
                (Some(new), Some(open)) => Some(new.after(open)),
                (new, open) => new.or(open),
            },
            // Another save is shown now: only what was asked about it stays.
            None => open.filter(|open| return open.is_ahead),
        };
        if let Some(changes) = &mut self.changes
        {
            // Saving it is no news, but it is saved then.
            changes.is_unsaved &= is_ahead_of_save(map);
        }
        self.settle_changes(map);
    }

    pub(super) fn settle_changes(&mut self, map: &ShownMap)
    {
        if let Some(changes) = &mut self.changes
        {
            changes.is_ahead = false;
            changes.find(map);
        }
        if self.changes.as_ref().is_some_and(|changes| return changes.shown.is_empty() && !changes.is_of_session)
        {
            self.changes = None;
        }
    }

    /// Show these on the map, and go to where they are.
    pub(crate) fn show_changes(&mut self, changes: MapChanges)
    {
        self.session = None;
        self.changes = Some(MapChanges { is_ahead: true, ..changes });
        self.selected = None;
        self.pins.selected = None;
        self.changes_in_view = true;
        if !self.load.is_running()
            && let Some(map) = self.map.clone()
        {
            self.settle_changes(&map);
        }
    }

    /// Whether the save did something with this marker that the map still tells.
    pub(crate) fn has_changed(&self, marker: usize) -> bool
    {
        return self.changes.as_ref().is_some_and(|changes| return changes.shown.iter().any(|change| return change.marker == marker));
    }

    /// Bring all that changed into view when that was asked for. Returns whether the
    /// map was moved.
    pub(super) fn view_changes_if_wanted(&mut self, map: &ShownMap, canvas: egui::Rect, picture: egui::Vec2) -> bool
    {
        let Some(changes) = self.changes.as_ref().filter(|changes| return self.changes_in_view && !changes.is_ahead) else
        {
            return false;
        };
        self.changes_in_view = false;
        let markers = changes.shown.iter().filter_map(|change| return map.model.markers.get(change.marker));
        let places = markers.filter_map(|marker| return map.place(marker));
        let part = places.map(|place| return egui::Rect::from_min_max(place, place)).reduce(|one, other| return one.union(other));
        if let Some(part) = part
        {
            self.camera.show_part_in(self.room_beside_card(canvas), canvas, picture, part, MARKER_ZOOM);
        }
        return part.is_some();
    }

    /// What the card in the upper left corner leaves of the map, where that is the larger
    /// part of it; otherwise all of the map.
    pub(crate) fn room_beside_card(&self, canvas: egui::Rect) -> egui::Rect
    {
        let left = self.changes_beside.filter(|left| return canvas.right() - left > canvas.width() / 2.0);
        return left.map_or(canvas, |left| return canvas.with_min_x(left));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::tests::sample_map;
    use crate::capabilities::progress::{BesideSave, ItemSteps, item_key};

    /// The sample map with these of its markers done.
    fn with_done(done: &[&str]) -> ShownMap
    {
        let mut map = sample_map();
        for marker in &mut map.model.markers
        {
            marker.state = if done.contains(&marker.item_id.as_str()) { MarkerState::Done } else { MarkerState::Missing };
        }
        return map;
    }

    fn told(panel: &MapPanelState) -> Vec<usize>
    {
        let changes = panel.changes.iter().flat_map(|changes| return changes.all());
        return changes.filter(|change| return change.news == News::Done).map(|change| return change.marker).collect();
    }

    /// That map with so much of the second tag.
    fn with_steps(done: &[&str], steps: usize) -> ShownMap
    {
        let mut map = with_done(done);
        let steps = ItemSteps { called: "fares".to_string(), done: steps, count: 50, next: None };
        map.model.progress.steps.insert(item_key("tags", "tag-2"), steps);
        return map;
    }

    #[test]
    fn a_newer_save_tells_what_it_did_until_that_is_closed()
    {
        let mut panel = MapPanelState::default();
        panel.show(Ok(with_done(&["tag-1"])));
        assert!(panel.changes.is_none(), "the first save that is read is no news");
        panel.show(Ok(with_done(&["tag-1"])));
        assert!(panel.changes.is_none(), "nor is one that did nothing");
        panel.show(Ok(with_done(&["tag-1", "tag-2"])));
        assert_eq!(told(&panel), [1]);
        assert!(panel.has_changed(1) && !panel.has_changed(0));
        panel.show(Ok(with_done(&["tag-1", "tag-2", "jump-1"])));
        assert_eq!(told(&panel), [2, 1], "the newest first, and the one before is still there");
        panel.changes = None;
        panel.show(Ok(with_done(&["tag-1", "tag-2", "jump-1", "jump-2"])));
        assert_eq!(told(&panel), [3]);
    }

    #[test]
    fn what_was_done_in_the_game_is_told_as_not_saved_until_it_is()
    {
        let mut panel = MapPanelState::default();
        panel.show(Ok(with_done(&["tag-1"])));
        let mut playing = with_done(&["tag-1", "tag-2"]);
        playing.model.beside_save = Some(BesideSave { not_saved: 1, only_saved: 0 });
        panel.show(Ok(playing));
        let is_unsaved = |panel: &MapPanelState| return panel.changes.as_ref().map(|changes| return changes.is_unsaved);
        assert_eq!((told(&panel), is_unsaved(&panel)), (vec![1], Some(true)));
        panel.show(Ok(with_done(&["tag-1", "tag-2"])));
        assert_eq!((told(&panel), is_unsaved(&panel)), (vec![1], Some(false)), "the save has it now, and it is still what was done last");
    }

    #[test]
    fn what_is_further_along_is_news_too_until_it_is_done()
    {
        let mut panel = MapPanelState::default();
        let further = |panel: &MapPanelState| return panel.changes.iter().flat_map(|changes| return changes.all().to_vec()).collect::<Vec<Change>>();
        panel.show(Ok(with_steps(&["tag-1"], 3)));
        panel.show(Ok(with_steps(&["tag-1"], 11)));
        assert_eq!(further(&panel), [Change { marker: 1, news: News::Further { was: Some(3) } }]);
        panel.show(Ok(with_steps(&["tag-1"], 20)));
        assert_eq!(further(&panel), [Change { marker: 1, news: News::Further { was: Some(3) } }], "from where the first of them began");
        assert_eq!(panel.changes.as_ref().map(MapChanges::counts), Some([0, 1, 0]));
        panel.show(Ok(with_steps(&["tag-1", "tag-2"], 50)));
        assert_eq!(further(&panel), [Change { marker: 1, news: News::Done }], "once, as the most that can be said");
        panel.changes = None;
        panel.show(Ok(with_steps(&["tag-1"], 40)));
        panel.changes = None;
        panel.show(Ok(with_steps(&["tag-1"], 30)));
        assert!(panel.changes.is_none(), "less of it is no news");
    }

    #[test]
    fn another_playthrough_and_a_save_that_was_picked_are_no_news()
    {
        let mut panel = MapPanelState::default();
        panel.show(Ok(with_done(&["tag-1", "tag-2"])));
        panel.show(Ok(with_done(&["jump-1"])));
        assert!(panel.changes.is_none(), "more is open again than was done");
        let mut picked = with_done(&["jump-1", "tag-1", "tag-2"]);
        (picked.save.is_picked, picked.save.place) = (true, std::path::PathBuf::from("X:/saves/other").into());
        panel.show(Ok(picked));
        assert!(panel.changes.is_none());
    }

    #[test]
    fn a_save_that_cannot_be_read_for_a_moment_hides_no_news()
    {
        let mut panel = MapPanelState::default();
        panel.show(Ok(with_done(&["tag-1"])));
        panel.show(Err("half written".to_string()));
        panel.show(Ok(with_done(&["tag-1", "tag-2"])));
        assert_eq!(told(&panel), [1]);
        panel.last_read = None;
        panel.show(Ok(with_done(&["tag-1", "tag-2", "jump-1"])));
        assert_eq!(told(&panel), [2, 1], "nor does reading all files again");
    }

    #[test]
    fn what_was_asked_for_waits_for_its_save_and_comes_into_view()
    {
        let mut panel = MapPanelState::default();
        let asked = MapChanges {
            done: vec![MarkerKey { category: "tags".to_string(), item: "tag-1".to_string() }, MarkerKey { category: "gone".to_string(), item: "x".to_string() }],
            since: Some(1),
            ..MapChanges::default()
        };
        panel.show_changes(asked.clone());
        assert_eq!(told(&panel), Vec::<usize>::new(), "no map is read yet");
        panel.show(Ok(with_done(&["tag-1"])));
        assert_eq!(told(&panel), [0], "only what the map has");
        let map = panel.map.clone().expect("the map is shown");
        let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0));
        let picture = map.picture_size().expect("the sample has a picture");
        assert!(panel.view_changes_if_wanted(&map, canvas, picture));
        assert!(!panel.view_changes_if_wanted(&map, canvas, picture), "once");
        panel.show(Ok(with_done(&[])));
        assert!(panel.changes.is_none(), "it is not done in this save");
        panel.show_changes(MapChanges { done: vec![MarkerKey { category: "gone".to_string(), item: "x".to_string() }], ..asked });
        assert!(panel.changes.is_none(), "nothing of it is on this map");
    }
}
