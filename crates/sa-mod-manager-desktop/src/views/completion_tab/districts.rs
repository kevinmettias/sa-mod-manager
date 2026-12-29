//! The districts under the city or county they lie in, with a line over each that
//! says how much of it is done and what can be done there now. A click on that
//! line folds its districts away.

use eframe::egui::{self, Align, CornerRadius, Layout, Sense, UiBuilder, vec2};
use super::super::super::theme::{self, colors};
use super::super::super::window::CardOrder;
use super::super::fact_table::{row, value};
use super::super::hint::{Explained, hint_below, title_of_card};
use super::super::hints;
use super::super::icons::{Icon, icon_button};
use super::super::progress_marks::{progress_bar, share_of, whole_percent};
use super::card_sections::{Opening, waits};
use super::listing::{ItemGroup, worth_in_figures};
use crate::capabilities::world_map::regions::{ELSEWHERE, region_name};

const LINE_HEIGHT: f32 = 34.0;
const CHEVRON: f32 = 14.0;
const BAR_WIDTH: f32 = 110.0;

/// From this width on, the line has room for the bar and for what is left to gain.
const WITH_BAR: f32 = 560.0;

/// Where the figures begin, so that those of all regions stand below each other.
const BAR_AT: f32 = 230.0;
const SHARE_AT: f32 = 352.0;
const NOW_AT: f32 = 396.0;
const WORTH_AT: f32 = 456.0;

/// A region with fewer than one open district in so many is one that the story has yet
/// to open.
const SHUT_BELOW: usize = 4;

/// So many districts are taken in at a glance, and need no regions over them.
pub(super) const FEW_DISTRICTS: usize = 9;

/// A city or county, with its districts that have something left.
pub(super) struct Region<'a>
{
    pub(super) name: &'a str,
    /// The map can show it alone.
    has_map: bool,
    /// What its cards say together, also those of the districts that are complete. A
    /// district that reaches into another region is counted whole, as its card does.
    done: usize,
    total: usize,
    now: usize,
    /// What is left there adds so much to the game's own percentage.
    worth: f64,
    /// Something can be done there now, or nobody says when.
    pub(super) ready: Vec<&'a ItemGroup>,
    /// Everything there waits for the story.
    pub(super) waiting: Vec<&'a ItemGroup>,
}

impl<'a> Region<'a>
{
    fn of(name: &'a str, has_map: bool, groups: &[&'a ItemGroup], order: CardOrder) -> Self
    {
        let here = || return groups.iter().copied().filter(|group| return region_of(group) == name);
        let left = here().filter(|group| return !group.is_complete());
        let (mut waiting, mut ready): (Vec<&ItemGroup>, Vec<&ItemGroup>) = left.partition(|group| return waits(group));
        if order == CardOrder::Game
        {
            ready.sort_by_key(|group| return group.open.now == 0);
            waiting.sort_by_cached_key(|group| return Opening::of(group).map_or(usize::MAX, |opening| return opening.away));
        }
        return Self {
            name,
            has_map,
            done: here().map(|group| return group.done).sum(),
            total: here().map(|group| return group.total).sum(),
            now: here().map(|group| return group.open.now).sum(),
            worth: here().map(|group| return group.worth).sum(),
            ready,
            waiting,
        };
    }

    /// The district that comes first, which decides where the region stands.
    fn first_of(&self, groups: &[&ItemGroup]) -> usize
    {
        let is_here = |group: &&ItemGroup| return region_of(group) == self.name && !group.is_complete();
        return groups.iter().position(is_here).unwrap_or(usize::MAX);
    }

    /// Nearly all of its districts wait: a bridge to it does not open a city.
    fn is_shut(&self) -> bool
    {
        let districts = self.ready.len().saturating_add(self.waiting.len());
        return self.ready.len().saturating_mul(SHUT_BELOW) < districts;
    }

    /// Nothing of what lies in no region, which has no districts either.
    fn districts_in_words(&self) -> Option<String>
    {
        return match self.ready.len().saturating_add(self.waiting.len())
        {
            _ if self.name == ELSEWHERE => None,
            1 => Some("1 district".to_string()),
            districts => Some(format!("{districts} districts")),
        };
    }

    fn share(&self) -> String
    {
        return whole_percent(f64::from(share_of(self.done, self.total)) * 100.0);
    }

    /// The whole line, for who does not see it.
    fn in_words(&self) -> String
    {
        let done = format!("{} of {} done", self.done, self.total);
        let now = (self.now > 0).then(|| return format!("{} can be done now", self.now));
        let worth = worth_in_figures(self.worth).map(|worth| return format!("what is left adds {worth} to the game's own percentage"));
        let words = [Some(self.name.to_string()), self.districts_in_words(), Some(done), now, worth];
        return words.into_iter().flatten().collect::<Vec<_>>().join(", ");
    }
}

/// The card of the line over a region: each figure of it in words, and what a click does.
fn about_region(ui: &mut egui::Ui, region: &Region<'_>)
{
    let ink = colors(ui).text;
    title_of_card(ui, region.name);
    let known = [
        ("Done", Some(format!("{} of {}, {}", region.done, region.total, region.share()))),
        ("Left in", region.districts_in_words()),
        ("Now", (region.now > 0).then(|| return format!("{} can be done at this point of the story", region.now))),
        ("Worth", worth_in_figures(region.worth).map(|worth| return format!("What is left adds {worth} to the game's own percentage"))),
    ];
    for (label, words) in known
    {
        if let Some(words) = words
        {
            row(ui, label, |ui| value(ui, &words, ink));
        }
    }
    hint_below(ui, &hints::completion::REGION_LINE);
}

/// Where a district lies. What has no known place lies elsewhere.
fn region_of(group: &ItemGroup) -> &str
{
    return region_name(group.region.as_deref());
}

/// The districts by region, and those that are complete after all of them. `names`
/// has the regions in the order of the game, which holds until another is asked
/// for, with those that the story has yet to open behind the others. In another the
/// region with the first district comes first, and what lies in none still last.
pub(super) fn by_region<'a>(groups: &[&'a ItemGroup], names: &[&'a str], order: CardOrder) -> (Vec<Region<'a>>, Vec<&'a ItemGroup>)
{
    let elsewhere = (!names.contains(&ELSEWHERE)).then_some((ELSEWHERE, false));
    let named = names.iter().map(|name| return (*name, true)).chain(elsewhere);
    let all = named.map(|(name, has_map)| return Region::of(name, has_map, groups, order));
    let mut regions: Vec<Region<'_>> = all.filter(|region| return !(region.ready.is_empty() && region.waiting.is_empty())).collect();
    match order
    {
        CardOrder::Game => regions.sort_by_key(Region::is_shut),
        CardOrder::Name => regions.sort_by_key(|region| return region.name.to_lowercase()),
        CardOrder::MostNow | CardOrder::NearlyDone | CardOrder::Nearest | CardOrder::MostToGain =>
        {
            regions.sort_by_cached_key(|region| return region.first_of(groups));
        }
    }
    regions.sort_by_key(|region| return region.name == ELSEWHERE);
    return (regions, groups.iter().copied().filter(|group| return group.is_complete()).collect());
}

/// What was clicked on the line over a region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RegionLineClick
{
    /// Fold its districts away, or show them again.
    Turn,
    ShowOnMap,
}

/// The line over the districts of a region, which `is_open` shows below it.
pub(super) fn region_line(ui: &mut egui::Ui, region: &Region<'_>, is_open: bool) -> Option<RegionLineClick>
{
    let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
    let turned = response.clicked().then_some(RegionLineClick::Turn);
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, is_open, region.in_words()));
    if !ui.is_rect_visible(line)
    {
        return turned;
    }
    let colors = colors(ui);
    let is_near = response.hovered() || response.has_focus();
    if is_near
    {
        ui.painter().rect_filled(line, CornerRadius::same(theme::CONTROL_CORNER), colors.hovered);
    }
    let mut inside = ui.new_child(UiBuilder::new().max_rect(line.shrink2(vec2(6.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
    inside.spacing_mut().item_spacing.x = 10.0;
    let to_the_map = told_in_line(&mut inside, region, is_open);
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    // The button has words of its own, which those of the line would keep away.
    if !to_the_map.as_ref().is_some_and(egui::Response::hovered)
    {
        response.explained_by(|ui| about_region(ui, region));
    }
    let is_map_wanted = to_the_map.is_some_and(|button| return button.clicked());
    return if is_map_wanted { Some(RegionLineClick::ShowOnMap) } else { turned };
}

/// Returns the button to the map, where the region has one.
fn told_in_line(ui: &mut egui::Ui, region: &Region<'_>, is_open: bool) -> Option<egui::Response>
{
    let colors = colors(ui);
    let has_bar = ui.available_width() >= WITH_BAR;
    let left = ui.cursor().left();
    // Behind a long name the figures stand where there is room.
    let begin_at = |ui: &mut egui::Ui, place: f32| ui.add_space(if has_bar { (left + place - ui.cursor().left()).max(0.0) } else { 0.0 });
    let (mark, _) = ui.allocate_exact_size(egui::Vec2::splat(CHEVRON), Sense::hover());
    let openness = ui.ctx().animate_bool(egui::Id::new(("region_open", region.name)), is_open);
    super::super::cards::paint_fold_mark(ui.painter(), mark.center(), openness, colors.muted);
    let words = |text: egui::RichText| return egui::Label::new(text).selectable(false);
    ui.add(words(theme::strong(ui, region.name, theme::SUBTITLE_SIZE)));
    if let Some(districts) = region.districts_in_words().filter(|_| return has_bar)
    {
        ui.add(words(theme::muted(ui, districts)));
    }
    if has_bar
    {
        begin_at(ui, BAR_AT);
        progress_bar(ui, BAR_WIDTH, share_of(region.done, region.total));
    }
    begin_at(ui, SHARE_AT);
    ui.add(words(theme::muted(ui, region.share())));
    begin_at(ui, NOW_AT);
    if region.now > 0
    {
        let now = theme::strong(ui, format!("{} now", region.now), theme::SMALL_SIZE);
        ui.add(words(now.color(theme::ink(ui, colors.accent))));
    }
    if let Some(worth) = worth_in_figures(region.worth).filter(|_| return has_bar)
    {
        begin_at(ui, WORTH_AT);
        ui.add(words(egui::RichText::new(worth).size(theme::SMALL_SIZE).color(colors.muted)));
    }
    if !region.has_map
    {
        return None;
    }
    let name = format!("Show {} on the map", region.name);
    let show = |ui: &mut egui::Ui| return icon_button(ui, Icon::Map, hints::completion::MAP_OF_REGION.named(name));
    return Some(ui.with_layout(Layout::right_to_left(Align::Center), show).inner);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::card_sections::put_in_order;
    use super::super::card_sections::tests::{group, item};
    use crate::capabilities::progress::{Availability, Waiting};

    /// A district of `region` with so many items to do now, or else so many missions
    /// before the first of them.
    fn district(name: &str, region: Option<&str>, done: usize, now: Result<usize, usize>) -> ItemGroup
    {
        let waits = |away: usize| return item(None, Availability::Later(Waiting { after: vec!["The Bridge".to_string()], away, ..Waiting::default() }));
        return ItemGroup {
            region: region.map(str::to_string),
            category: None,
            items: now.err().map(waits).into_iter().collect(),
            ..group(name, (done, 4), false, now.unwrap_or(0))
        };
    }

    fn sample() -> Vec<ItemGroup>
    {
        return vec![
            district("Bay", Some("Harbour"), 1, Ok(1)),
            district("Creek", Some("Old Town"), 0, Err(9)),
            district("Docks", Some("Harbour"), 4, Ok(0)),
            district("Eastside", Some("Old Town"), 2, Ok(2)),
            district("Fields", Some("Old Town"), 0, Err(2)),
            district("Place not known", None, 0, Ok(3)),
        ];
    }

    fn told(groups: &[ItemGroup], order: CardOrder) -> Vec<String>
    {
        let mut shown: Vec<&ItemGroup> = groups.iter().collect();
        put_in_order(&mut shown, order);
        let names = |groups: &[&ItemGroup]| return groups.iter().map(|group| return group.name.as_str()).collect::<Vec<_>>().join(", ");
        let (regions, complete) = by_region(&shown, &["Old Town", "Harbour"], order);
        let in_words = |region: &Region<'_>| return format!("{}: {} / {}", region.name, names(&region.ready), names(&region.waiting));
        return regions.iter().map(in_words).chain([names(&complete)]).collect();
    }

    #[test]
    fn districts_stand_under_their_region_and_the_complete_ones_last()
    {
        let groups = sample();
        assert_eq!(told(&groups, CardOrder::Game), [
            "Old Town: Eastside / Fields, Creek",
            "Harbour: Bay / ",
            "Elsewhere: Place not known / ",
            "Docks",
        ], "what opens next stands first of what waits");
        assert_eq!(told(&groups, CardOrder::Name), [
            "Harbour: Bay / ",
            "Old Town: Eastside / Creek, Fields",
            "Elsewhere: Place not known / ",
            "Docks",
        ]);
    }

    #[test]
    fn a_region_that_the_story_has_yet_to_open_stands_behind_the_others()
    {
        let mut groups = sample();
        let shut = ["G", "H", "I", "J"].map(|name| return district(name, Some("Old Town"), 0, Err(9)));
        groups.extend(shut);
        let first = |order: CardOrder| return told(&groups, order).first().cloned().unwrap_or_default();
        assert_eq!(first(CardOrder::Game), "Harbour: Bay / ", "one open district of seven does not open the town");
        assert!(first(CardOrder::MostNow).starts_with("Old Town"), "what is asked for holds");
    }

    #[test]
    fn the_region_with_the_first_district_comes_first_and_elsewhere_never()
    {
        let mut groups = sample();
        groups.push(district("Gardens", Some("Harbour"), 3, Ok(1)));
        let regions = |order: CardOrder| return told(&groups, order).into_iter().filter_map(|line| return line.split_once(':').map(|(name, _)| return name.to_string())).collect::<Vec<_>>();
        assert_eq!(regions(CardOrder::MostNow), ["Old Town", "Harbour", ELSEWHERE], "there most can be done, except for what lies nowhere");
        assert_eq!(regions(CardOrder::NearlyDone), ["Harbour", "Old Town", ELSEWHERE], "a complete district does not count");
    }

    #[test]
    fn the_line_over_a_region_counts_what_its_cards_do()
    {
        let mut groups = sample();
        for group in &mut groups
        {
            group.worth = 1.5;
        }
        let shown: Vec<&ItemGroup> = groups.iter().collect();
        let (regions, _) = by_region(&shown, &["Old Town", "Harbour"], CardOrder::Game);
        let words: Vec<String> = regions.iter().map(Region::in_words).collect();
        assert_eq!(words, [
            "Old Town, 3 districts, 2 of 12 done, 2 can be done now, what is left adds +4.5% to the game's own percentage",
            "Harbour, 1 district, 5 of 8 done, 1 can be done now, what is left adds +3% to the game's own percentage",
            "Elsewhere, 0 of 4 done, 3 can be done now, what is left adds +1.5% to the game's own percentage",
        ]);
        assert_eq!(regions.iter().map(|region| return region.has_map).collect::<Vec<_>>(), [true, true, false], "the map has no place for what is nowhere");
    }

    #[test]
    fn a_click_on_the_line_folds_a_region_and_one_on_its_button_opens_the_map()
    {
        let groups = sample();
        let shown: Vec<&ItemGroup> = groups.iter().collect();
        let (regions, _) = by_region(&shown, &["Old Town", "Harbour"], CardOrder::Game);
        let region = regions.first().expect("the old town");
        let context = egui::Context::default();
        let frame = |events: Vec<egui::Event>| {
            let mut clicked = None;
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(800.0, 200.0)));
            let _ = context.run(egui::RawInput { screen_rect, events, ..Default::default() }, |context| {
                egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| clicked = region_line(ui, region, true));
            });
            return clicked;
        };
        let click = |x: f32| {
            let at = egui::pos2(x, LINE_HEIGHT / 2.0);
            let button = |pressed: bool| return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            frame(vec![egui::Event::PointerMoved(at)]);
            assert_eq!(frame(vec![egui::Event::PointerMoved(at), button(true)]), None);
            return frame(vec![button(false)]);
        };
        assert_eq!(click(60.0), Some(RegionLineClick::Turn));
        assert_eq!(click(500.0), Some(RegionLineClick::Turn), "the empty part of the line is part of it");
        assert_eq!(click(780.0), Some(RegionLineClick::ShowOnMap));
    }
}
