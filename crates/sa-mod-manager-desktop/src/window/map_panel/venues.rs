//! Places that the package lists for themselves, such as the shops: many items share them,
//! and have none of their own. Which of them the filters show, whose card is open, and where
//! they lie.

use super::{MapPanelState, MarkerKey, ShownMap};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::{MapMarker, MarkerState};
use crate::capabilities::world_map::route::distance;
use crate::capabilities::world_map::useful_places::{Venue, UsefulPlaces};

/// What stands before the name of such places where a category has its id. No id of a
/// category has a slash.
const PLACE: &str = "place/";

/// Two places nearer to each other than this many units of the game are one stop.
const BESIDE: f64 = 12.0;

/// The places of one name as the map shows them, such as the shops of a chain.
#[derive(Clone, Copy)]
pub(crate) struct VenueKind<'m>
{
    pub(crate) venue: &'m Venue,
    pub(crate) places: &'m UsefulPlaces,
}

impl<'m> VenueKind<'m>
{
    pub(crate) fn name(self) -> &'m str
    {
        return self.places.spec.name.as_str();
    }

    /// What the list of hidden categories calls them.
    pub(crate) fn id(self) -> String
    {
        return format!("{PLACE}{}", self.name());
    }

    /// The category of most of what is sold there. It gives the shops their look.
    pub(crate) fn category(self) -> &'m str
    {
        let mut most: (&str, usize) = ("", 0);
        for goods in self.venue.goods.chunk_by(|one, other| return one.category == other.category)
        {
            let category = goods.first().map_or("", |item| return item.category.as_str());
            if goods.len() > most.1
            {
                most = (category, goods.len());
            }
        }
        return most.0;
    }

    /// What is selected on the map while the card of its shop number `index` is open.
    pub(crate) fn key(self, index: usize) -> MarkerKey
    {
        return MarkerKey { category: self.id(), item: index.to_string() };
    }

    pub(crate) fn worlds(self) -> impl Iterator<Item = [f64; 2]> + 'm
    {
        return self.places.places.iter().map(|place| return place.world);
    }

    /// What this one is called, and what there is to say of it alone.
    pub(crate) fn told_of(self, index: usize) -> (Option<&'m str>, Option<&'m str>)
    {
        let place = self.places.places.get(index);
        return place.map(|place| return (place.name.as_deref(), place.note.as_deref())).unwrap_or_default();
    }

    /// The others of its kind that lie so near that the player finds them as well.
    pub(crate) fn beside(self, index: usize) -> impl Iterator<Item = usize>
    {
        let here = self.worlds().nth(index);
        let is_near = move |world: [f64; 2]| return here.is_some_and(|here| return distance(here, world) < BESIDE);
        return self.worlds().enumerate().filter(move |(other, world)| return *other != index && is_near(*world)).map(|(other, _)| return other);
    }

    /// Whether what is said of this one and the name of its kind have every word.
    fn is_told_of(self, index: usize, words: &SearchWords) -> bool
    {
        let (name, note) = self.told_of(index);
        let told: Vec<&str> = [name, note, Some(self.name())].into_iter().flatten().collect();
        return words.left_by(&told).is_empty();
    }

    /// What is not done yet of what is sold there.
    pub(crate) fn left(self) -> impl Iterator<Item = &'m MapMarker>
    {
        return self.venue.goods.iter().filter(|item| return item.is_open());
    }
}

impl ShownMap
{
    /// The shops of this map, in the order of the package.
    pub(crate) fn venues(&self) -> impl Iterator<Item = VenueKind<'_>>
    {
        let kinds = &self.model.landmarks.useful_places;
        return self.model.venues.iter().filter_map(|shop| return Some(VenueKind { venue: shop, places: kinds.get(shop.kind)? }));
    }

    /// The shops that have this item, and which one of them this key is about.
    pub(crate) fn venue_of(&self, key: &MarkerKey) -> Option<(VenueKind<'_>, usize)>
    {
        let name = key.category.strip_prefix(PLACE)?;
        let chain = self.venues().find(|chain| return chain.name() == name)?;
        let index = key.item.parse::<usize>().ok()?;
        return (index < chain.places.places.len()).then_some((chain, index));
    }

    /// How far the nearest place of a kind is from who can go there; none without a player.
    pub(crate) fn away_from_nearest(&self, chain: VenueKind<'_>) -> Option<f64>
    {
        let players = &self.model.players;
        return chain.worlds().flat_map(|world| return players.iter().map(move |player| return distance(player.world, world))).min_by(f64::total_cmp);
    }

    /// The shop of a chain that is nearest to who can go there, and all of them in that
    /// order with how far they are. Without a player they stay as the game has them.
    pub(crate) fn by_distance(&self, chain: VenueKind<'_>) -> Vec<(usize, [f64; 2], Option<f64>)>
    {
        let away = |world: [f64; 2]| return self.model.players.iter().map(|player| return distance(player.world, world)).min_by(f64::total_cmp);
        let mut each: Vec<_> = chain.worlds().enumerate().map(|(index, world)| return (index, world, away(world))).collect();
        each.sort_by(|(_, _, one), (_, _, other)| return one.unwrap_or(0.0).total_cmp(&other.unwrap_or(0.0)));
        return each;
    }
}

/// Every shop as a stop that a route can lead to: something is left there while anything
/// of it can be bought now. It has the key that its card has.
pub(super) fn shop_stops(map: &ShownMap) -> Vec<MapMarker>
{
    let of_chain = |chain: VenueKind<'_>| -> Vec<MapMarker> {
        let next = chain.left().find(|item| return item.can_be_done_now());
        let Some(any) = next.or(chain.venue.goods.first()) else
        {
            return Vec::new();
        };
        let state = if next.is_some() { MarkerState::Missing } else { MarkerState::Done };
        let stop = |(index, world): (usize, [f64; 2])| {
            let MarkerKey { category, item } = chain.key(index);
            return MapMarker {
                category,
                item_id: item,
                item_name: chain.name().to_string(),
                state,
                world: Some(world),
                area: map.model.district_at(world).map(str::to_string),
                region: map.model.region_at(world).map(str::to_string),
                is_left_out: false,
                is_perhaps_missing: false,
                ..any.clone()
            };
        };
        return chain.worlds().enumerate().map(stop).collect();
    };
    return map.venues().flat_map(of_chain).collect();
}

impl ShownMap
{
    /// The places that a category of this id stands for, such as the shops of one name.
    pub(crate) fn venue_by_id(&self, id: &str) -> Option<VenueKind<'_>>
    {
        let name = id.strip_prefix(PLACE)?;
        return self.venues().find(|chain| return chain.name() == name);
    }

    /// The item or the shop that a route stops at.
    pub(crate) fn stop_marker(&self, key: &MarkerKey) -> Option<&MapMarker>
    {
        return self.marker(key).or_else(|| return self.shop_stops.iter().find(|stop| return key.is(stop)));
    }

    /// Of each name one shop to go to, where something can be bought now. From `start` on
    /// it is always the nearest to the one before, so that a name with many shops is
    /// visited where it lies on the way.
    pub(crate) fn shopping_stops(&self, start: [f64; 2], wants: impl Fn(VenueKind<'_>) -> bool, is_closed: impl Fn([f64; 2]) -> bool) -> Vec<MarkerKey>
    {
        let mut left: Vec<&MapMarker> = self
            .shop_stops
            .iter()
            .filter(|stop| return stop.state == MarkerState::Missing && stop.world.is_some_and(|world| return !is_closed(world)))
            .filter(|stop| return self.venue_by_id(&stop.category).is_some_and(&wants))
            .collect();
        let (mut here, mut stops) = (start, Vec::new());
        let away = |here: [f64; 2], stop: &MapMarker| return stop.world.map_or(f64::INFINITY, |world| return distance(here, world));
        while let Some(next) = left.iter().copied().min_by(|one, other| return away(here, one).total_cmp(&away(here, other)))
        {
            here = next.world.unwrap_or(here);
            stops.push(MarkerKey::of(next));
            left.retain(|stop| return stop.category != next.category);
        }
        return stops;
    }
}

impl MapPanelState
{
    /// Plan a route through the shops where something can be bought now, as soon as the
    /// map is there: of these categories, or of all where none is given.
    pub(crate) fn want_shopping(&mut self, categories: Vec<String>)
    {
        (self.route_wanted, self.route_start, self.start_asked) = (true, None, false);
        (self.route_through, self.shopping_wanted) = (None, Some(categories));
        self.plan_wanted_route(None);
    }

    /// The shops that such a route leads to. Those that are switched off are left out, but
    /// not when somebody asks for what they sell.
    pub(super) fn shopping_places(&self, map: &ShownMap, start: [f64; 2], categories: &[String]) -> Vec<MarkerKey>
    {
        let wants = |chain: VenueKind<'_>| return if categories.is_empty()
        {
            !self.is_venue_off(chain)
        }
        else
        {
            chain.left().any(|item| return item.can_be_done_now() && categories.contains(&item.category))
        };
        return map.shopping_stops(start, wants, |world| return !self.through_closed && super::is_closed_at(map, world));
    }

    /// The shop whose card is open.
    pub(crate) fn selected_venue<'m>(&self, map: &'m ShownMap) -> Option<(VenueKind<'m>, usize)>
    {
        return map.venue_of(self.selected.as_ref()?);
    }

    /// Open the card of a shop.
    pub(crate) fn select_venue(&mut self, key: MarkerKey)
    {
        self.selected = Some(key);
        self.is_alone = false;
        self.pins.selected = None;
        self.card_opened = true;
        self.notice = None;
    }

    /// Open the card of the place with this key and look at it. False when the map has none.
    pub(crate) fn go_to_venue(&mut self, map: &ShownMap, key: MarkerKey) -> bool
    {
        let Some((chain, index)) = map.venue_of(&key) else
        {
            return false;
        };
        self.switch_venue(chain, true);
        self.select_venue(key);
        if let Some(world) = chain.worlds().nth(index)
        {
            self.look_at_place(map, world);
        }
        return true;
    }

    /// Open the card of the nearest shop of this chain, with all of them in view.
    pub(crate) fn look_at_venues(&mut self, map: &ShownMap, name: &str)
    {
        let Some(chain) = map.venues().find(|chain| return chain.name() == name) else
        {
            return;
        };
        let by_distance = map.by_distance(chain);
        let fitting = by_distance.iter().find(|(index, world, _)| return self.is_spot_shown(map, chain, (*index, *world)));
        let Some((nearest, _, _)) = fitting.or(by_distance.first()).copied() else
        {
            return;
        };
        self.switch_venue(chain, true);
        self.select_venue(chain.key(nearest));
        self.venues_wanted = true;
    }

    /// Whether what is below a heading of the list of places is shown. Until somebody turns
    /// one, the first is open.
    pub(crate) fn is_heading_open(&self, heading: &str, is_first: bool) -> bool
    {
        return self.turned_headings.get(heading).copied().unwrap_or(is_first);
    }

    pub(crate) fn turn_heading(&mut self, heading: &str, is_open: bool)
    {
        self.turned_headings.insert(heading.to_string(), is_open);
    }

    /// Whether the user has these places off the map.
    pub(crate) fn is_venue_off(&self, chain: VenueKind<'_>) -> bool
    {
        return self.hidden_categories.contains(&chain.id());
    }

    pub(crate) fn switch_venue(&mut self, chain: VenueKind<'_>, is_on: bool)
    {
        if is_on
        {
            self.hidden_categories.remove(&chain.id());
        }
        else
        {
            self.hidden_categories.insert(chain.id());
        }
    }

    /// Whether the shops of a chain are seen with the filters as they are: something is
    /// sold there that the filters let through.
    pub(crate) fn shows_venue(&self, map: &ShownMap, chain: VenueKind<'_>) -> bool
    {
        return self.shows_venue_with(map, chain, None);
    }

    /// The same with the search words worked out once for every shop of a frame.
    pub(crate) fn shows_venue_with(&self, map: &ShownMap, chain: VenueKind<'_>, words: Option<&SearchWords>) -> bool
    {
        return !self.is_venue_off(chain) && self.lets_venue_through_with(map, chain, words);
    }

    /// The same for one that may be switched off.
    pub(crate) fn lets_venue_through(&self, map: &ShownMap, chain: VenueKind<'_>) -> bool
    {
        return self.lets_venue_through_with(map, chain, None);
    }

    pub(crate) fn lets_venue_through_with(&self, map: &ShownMap, chain: VenueKind<'_>, words: Option<&SearchWords>) -> bool
    {
        // Nobody of the story gives what is sold.
        if self.person.is_some()
        {
            return false;
        }
        let search = self.search.trim();
        let has_words = !search.is_empty();
        let made;
        let words = match words
        {
            Some(words) if has_words => Some(words),
            None if has_words =>
            {
                made = SearchWords::new(search);
                Some(&made)
            }
            _ => None,
        };
        let is_named = words.is_some_and(|words| return words.are_in(chain.name()));
        if chain.venue.goods.is_empty()
        {
            return !has_words || is_named || self.fitting_spots(chain).next().is_some();
        }
        return chain.venue.goods.iter().any(|item| {
            return !(self.only_missing && !item.is_open())
                && !(self.only_now && !item.can_be_done_now())
                && self.character.as_ref().is_none_or(|character| return item.can_be_done_by(character))
                && words.is_none_or(|words| return is_named || map.model.fits_search(item, words));
        });
    }

    /// The places of a kind that the search finds by what is said of each alone.
    pub(crate) fn fitting_spots<'m>(&self, chain: VenueKind<'m>) -> impl Iterator<Item = usize> + use<'m>
    {
        let words = SearchWords::new(&self.search);
        return (0..chain.places.places.len()).filter(move |index| return !words.is_empty() && chain.is_told_of(*index, &words));
    }

    /// Whether this one of a kind that is shown is let through: by the choice of a city or
    /// county, and by a search that finds single ones of it and not all.
    pub(crate) fn is_spot_shown(&self, map: &ShownMap, chain: VenueKind<'_>, (index, world): (usize, [f64; 2])) -> bool
    {
        return self.is_spot_shown_with(map, chain, (index, world), None);
    }

    /// The same with the search words worked out once for every shop place of a frame.
    pub(crate) fn is_spot_shown_with(&self, map: &ShownMap, chain: VenueKind<'_>, (index, world): (usize, [f64; 2]), words: Option<&SearchWords>) -> bool
    {
        let search = self.search.trim();
        let is_found = if search.is_empty()
        {
            true
        }
        else
        {
            let made;
            let words = match words
            {
                Some(words) => words,
                None =>
                {
                    made = SearchWords::new(search);
                    &made
                }
            };
            !chain.venue.goods.is_empty() || words.are_in(chain.name()) || chain.is_told_of(index, words)
        };
        return is_found && self.is_region_shown(map, world);
    }

    /// Whether a shop there is let through by the choice of a city or county.
    pub(crate) fn is_region_shown(&self, map: &ShownMap, world: [f64; 2]) -> bool
    {
        return self.region.as_ref().is_none_or(|region| return map.model.region_at(world) == Some(region.as_str()));
    }

    /// Whether the map is about the shops alone, or a search is on: then they are seen from
    /// afar too.
    pub(crate) fn are_venues_asked_for(&self, map: &ShownMap) -> bool
    {
        let is_hidden = |category: &String| return self.hidden_categories.contains(category);
        return !self.search.trim().is_empty() || map.model.layout.layers.iter().all(|layer| return is_hidden(&layer.category));
    }

    /// Whether any of them is shown.
    pub(super) fn venues_are_there(&self, map: &ShownMap) -> bool
    {
        return map.venues().any(|chain| return self.shows_venue(map, chain));
    }

    /// Where the shops lie that are shown.
    pub(super) fn shown_venues<'m>(&self, map: &'m ShownMap) -> impl Iterator<Item = [f64; 2]>
    {
        let are_meant = self.are_venues_asked_for(map);
        let shown = map.venues().filter(move |chain| return are_meant && self.shows_venue(map, *chain));
        return shown.flat_map(move |chain| {
            return chain.worlds().enumerate().filter(move |spot| return self.is_spot_shown(map, chain, *spot)).map(|(_, world)| return world);
        });
    }
}

#[cfg(test)]
pub(crate) mod tests
{
    use super::*;
    use super::super::tests::sample_map;
    use crate::capabilities::world_map::useful_places::{UsefulPlace, UsefulPlacesSpec};
    use std::sync::Arc;

    /// The sample map with two shops of one name, of whose two hats one is bought.
    pub(crate) fn sample_venues() -> ShownMap
    {
        let mut map = sample_map();
        let spec = UsefulPlacesSpec {
            name: "Hats".to_string(),
            items: vec!["clothes/*".to_string()],
            codec: Some("demo.shops".to_string()),
            own: Vec::new(),
            named: Vec::new(),
            listed_under: Some("Shops".to_string()),
            symbol: None,
            only_with: None,
            note: None,
        };
        let places = [[10.0, 10.0], [80.0, 80.0]].map(|world| return UsefulPlace::at(world, None)).into();
        let landmarks = Arc::get_mut(&mut map.model.landmarks).expect("nobody else has this map");
        landmarks.useful_places = vec![UsefulPlaces { spec, places }];
        let any = map.model.markers.first().expect("a marker").clone();
        let hat = |name: &str, state: MarkerState| {
            return MapMarker { category: "clothes".to_string(), item_id: name.to_string(), item_name: name.to_string(), world: None, state, ..any.clone() };
        };
        map.model.venues = vec![Venue { kind: 0, goods: vec![hat("Top hat", MarkerState::Done), hat("Cap", MarkerState::Missing)] }];
        return map;
    }

    #[test]
    fn a_heading_stays_as_somebody_turned_it_and_the_first_one_begins_open()
    {
        let mut panel = MapPanelState::default();
        assert!(panel.is_heading_open("Shops", true) && !panel.is_heading_open("Services", false));
        panel.turn_heading("Shops", false);
        panel.turn_heading("Services", true);
        assert!(!panel.is_heading_open("Shops", true) && panel.is_heading_open("Services", false));
    }

    #[test]
    fn the_nearest_place_of_a_kind_is_as_far_as_the_first_by_distance()
    {
        let mut map = sample_venues();
        map.model.players.clear();
        assert_eq!(map.away_from_nearest(map.venues().next().expect("a shop")), None, "nobody knows from where");
        map.model.players = vec![map.model.live_player([70.0, 80.0])];
        let chain = map.venues().next().expect("a shop");
        assert_eq!(map.away_from_nearest(chain), Some(10.0));
        assert_eq!(map.by_distance(chain).first().and_then(|(_, _, away)| return *away), Some(10.0));
    }

    #[test]
    fn a_shop_is_shown_while_the_filters_leave_something_of_it()
    {
        let map = sample_venues();
        let chain = map.venues().next().expect("a shop");
        let mut panel = MapPanelState { only_missing: true, ..MapPanelState::default() };
        assert!(panel.shows_venue(&map, chain), "the cap is still to be bought");
        panel.search = "top hat".to_string();
        assert!(!panel.shows_venue(&map, chain), "that one is bought");
        panel.only_missing = false;
        assert!(panel.shows_venue(&map, chain));
        panel.search = "hats".to_string();
        assert!(panel.shows_venue(&map, chain), "by its own name");
        panel.hidden_categories.insert(chain.id());
        assert!(!panel.shows_venue(&map, chain) && panel.lets_venue_through(&map, chain));
    }

    /// The sample map with two doors in the place of the shops. They serve nothing, and one
    /// has a name of its own.
    pub(crate) fn sample_doors() -> ShownMap
    {
        let mut map = sample_venues();
        let landmarks = Arc::get_mut(&mut map.model.landmarks).expect("nobody else has this map");
        for kind in &mut landmarks.useful_places
        {
            kind.spec.name = "Entrances".to_string();
            kind.spec.items.clear();
            kind.spec.symbol = Some("D".to_string());
            if let Some(door) = kind.places.last_mut()
            {
                (door.name, door.note) = (Some("Inside Track".to_string()), Some("Open 8:00 to 22:00".to_string()));
            }
        }
        map.model.venues.iter_mut().for_each(|venue| return venue.goods.clear());
        return map;
    }

    #[test]
    fn a_search_finds_a_single_place_by_its_own_name_or_note()
    {
        let map = sample_doors();
        let chain = map.venues().next().expect("the doors");
        for (words, shown) in [("", 2), ("entr", 2), ("inside TRACK", 1), ("22:00", 1)]
        {
            let panel = MapPanelState { search: words.to_string(), hidden_categories: map.categories_but(&[chain.id()]), ..MapPanelState::default() };
            assert!(panel.lets_venue_through(&map, chain), "{words}");
            assert_eq!(panel.shown_venues(&map).count(), shown, "{words}");
        }
        let mut panel = MapPanelState { search: "nothing".to_string(), ..MapPanelState::default() };
        assert!(!panel.lets_venue_through(&map, chain));
        panel.search = "track".to_string();
        panel.look_at_venues(&map, "Entrances");
        assert_eq!(panel.selected_venue(&map).map(|(_, index)| return index), Some(1), "the one that was searched for");
    }

    #[test]
    fn a_selected_shop_is_found_by_its_key_and_is_no_marker()
    {
        let map = sample_venues();
        let mut panel = MapPanelState::default();
        panel.look_at_venues(&map, "Hats");
        let (chain, _) = panel.selected_venue(&map).expect("the card of a shop");
        assert_eq!((chain.name(), chain.category()), ("Hats", "clothes"));
        assert!(panel.selected_marker(&map).is_none());
        panel.select_venue(chain.key(7));
        assert!(panel.selected_venue(&map).is_none(), "there are only two");
        panel.look_at_venues(&map, "Shoes");
        assert!(panel.selected_venue(&map).is_none(), "nobody sells those");
    }

    #[test]
    fn a_shopping_route_leads_to_one_shop_of_each_name_and_ends_when_all_is_bought()
    {
        let mut map = sample_venues();
        map.lay_overlays();
        let mut panel = MapPanelState { travel: crate::capabilities::world_map::route::Travel::Air, map: Some(Arc::new(map.clone())), ..MapPanelState::default() };
        panel.want_shopping(Vec::new());
        assert!(panel.start_asked, "the save does not tell where the player is");
        panel.start_route_at([70.0, 70.0]);
        let route = panel.route.as_ref().expect("a route");
        let worlds: Vec<[f64; 2]> = route.stops().iter().map(|stop| return stop.world).collect();
        assert_eq!(worlds, [[80.0, 80.0]], "the nearer one of the two, and no marker of the map");
        assert_eq!(panel.selected_venue(&map).map(|(chain, index)| return (chain.name(), index)), Some(("Hats", 1)), "its card opens");
        for item in map.model.venues.iter_mut().flat_map(|shop| return &mut shop.goods)
        {
            item.state = MarkerState::Done;
        }
        map.lay_overlays();
        let done = panel.route.as_mut().map(|route| return route.follow_save(&map, |_| return false));
        assert_eq!(done, Some(1), "the save has bought the rest");
        panel.map = Some(Arc::new(map));
        panel.want_shopping(vec!["clothes".to_string()]);
        panel.start_route_at([0.0, 0.0]);
        assert!(panel.notice.as_deref().is_some_and(|notice| return notice.starts_with("Nothing that is left")), "{:?}", panel.notice);
    }

    #[test]
    fn of_several_names_the_way_goes_on_to_the_nearest_from_shop_to_shop()
    {
        let mut map = sample_venues();
        let landmarks = Arc::get_mut(&mut map.model.landmarks).expect("nobody else has this map");
        let mut shoes = landmarks.useful_places.first().expect("a kind").clone();
        shoes.spec.name = "Shoes".to_string();
        shoes.places = [[78.0, 80.0], [-90.0, 0.0]].map(|world| return UsefulPlace::at(world, None)).into();
        landmarks.useful_places.push(shoes);
        let goods = Venue { kind: 1, ..map.model.venues.first().expect("goods").clone() };
        map.model.venues.push(goods);
        map.lay_overlays();
        let names = |start: [f64; 2]| {
            let stops = map.shopping_stops(start, |_| return true, |_| return false);
            return stops.into_iter().map(|key| return format!("{} {}", key.category, key.item)).collect::<Vec<_>>();
        };
        assert_eq!(names([0.0, 0.0]), ["place/Hats 0", "place/Shoes 0"], "the shoes that are nearer to the hats, not to the start");
        assert_eq!(names([79.0, 90.0]).len(), 2);
        assert!(map.shopping_stops([0.0, 0.0], |_| return true, |_| return true).is_empty(), "all of them lie in closed areas");
    }

    #[test]
    fn shops_come_into_view_with_the_rest_only_when_the_map_is_about_them()
    {
        let map = sample_venues();
        let mut panel = MapPanelState::default();
        assert_eq!(panel.shown_venues(&map).count(), 0);
        panel.hidden_categories = map.categories_but(&["clothes".to_string()]);
        assert_eq!(panel.shown_venues(&map).count(), 2, "nothing else is shown");
        panel.hidden_categories = map.categories_but(&["tags".to_string()]);
        assert_eq!(panel.shown_venues(&map).count(), 0, "the shops are switched off with the others");
    }

    #[test]
    fn a_link_to_what_is_sold_leads_to_the_shop()
    {
        let map = sample_venues();
        let mut panel = MapPanelState { map: Some(Arc::new(map.clone())), ..MapPanelState::default() };
        panel.follow_link("demo:clothes:Cap".to_string());
        panel.open_link();
        let chain = panel.selected_venue(&map).map(|(chain, _)| return chain.name());
        assert_eq!((chain, panel.notice.as_deref()), (Some("Hats"), None));
        panel.follow_link("demo:place/Hats:1".to_string());
        panel.open_link();
        assert_eq!(panel.selected_venue(&map).map(|(_, index)| return index), Some(1), "a stop of a route is one shop and not the nearest");
        // The same for a single place, which is told by its number.
        panel.follow_link("demo:place/Hats:1".to_string());
        panel.open_link();
        assert_eq!(panel.selected_venue(&map).map(|(_, index)| return index), Some(1));
    }
}
