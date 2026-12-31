//! The map of this window on a phone in the home network: switched on and off here, and told
//! what the window shows. The page and who may see it are in `sa-mod-manager-phone-map`.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use sa_mod_manager_phone_map::content::{Now, Picture, PictureFormat, Player, Way};
use sa_mod_manager_phone_map::{PhoneMap, QrCode, own_address, qr_code};

use super::game_icons::IconSource;
use super::graphics_memory::is_out_of_sight;
use super::map_picture::MapPicture;
use super::{BTreeMap, ManagerWindow, MapPanelState, ShownMap};
use crate::capabilities::world_map::measures::distance_in_words;
use crate::prelude::log_warn;
use crate::views::phone_places;

/// The longer side of the picture of the city. A phone can hold no larger one.
const LONGEST: usize = 4096;

/// How often the window is woken for a phone that looks.
const STEP: Duration = Duration::from_millis(200);

/// A phone that asked no longer ago looks at the map.
const LOOKED: Duration = Duration::from_secs(5);

/// The places are told again after this time, for whatever was switched in the lists.
const AGAIN: Duration = Duration::from_secs(1);

/// Something that is made beside the window.
type Coming<Thing> = Receiver<Result<Thing, String>>;

#[derive(Default)]
pub(crate) struct PhoneMapState
{
    /// The card with the switch and the address is shown.
    pub(crate) is_card_open: bool,
    /// Why it could not be switched on.
    pub(crate) error: Option<String>,
    on: Option<SwitchedOn>,
}

struct SwitchedOn
{
    page: PhoneMap,
    code: Option<QrCode>,
    /// The picture that the phone has or gets.
    city: Option<Arc<MapPicture>>,
    city_coming: Option<Coming<Vec<u8>>>,
    icons: Option<Arc<IconSource>>,
    icons_coming: Option<Coming<Vec<(String, Vec<u8>)>>>,
    /// The number that each icon has on the page.
    numbers: BTreeMap<String, usize>,
    /// The map whose places were told last, and when.
    told: Option<(Arc<ShownMap>, Instant)>,
}

/// Make something on a thread of its own, and wake the window when it is there.
fn beside<Thing: Send + 'static>(context: &egui::Context, make: impl FnOnce() -> Result<Thing, String> + Send + 'static) -> Coming<Thing>
{
    let (sender, receiver) = channel();
    let context = context.clone();
    std::thread::spawn(move || {
        // Nobody waits for it any more once the map was switched off.
        drop(sender.send(make()));
        context.request_repaint();
    });
    return receiver;
}

/// What has come by now. A thread that broke off brings nothing.
fn arrived<Thing>(coming: &mut Option<Coming<Thing>>) -> Option<Result<Thing, String>>
{
    let result = match coming.as_ref()?.try_recv()
    {
        Ok(result) => result,
        Err(TryRecvError::Empty) => return None,
        Err(TryRecvError::Disconnected) => Err("its making broke off".to_string()),
    };
    *coming = None;
    return Some(result);
}

pub(super) fn png_of(image: &egui::ColorImage) -> Result<Vec<u8>, String>
{
    let [width, height] = image.size.map(|side| return u32::try_from(side).unwrap_or(u32::MAX));
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let pixels: Vec<u8> = image.pixels.iter().flat_map(egui::Color32::to_srgba_unmultiplied).collect();
    let mut writer = encoder.write_header().map_err(|err| return err.to_string())?;
    writer.write_image_data(&pixels).map_err(|err| return err.to_string())?;
    writer.finish().map_err(|err| return err.to_string())?;
    return Ok(bytes);
}

impl PhoneMapState
{
    pub(crate) fn is_on(&self) -> bool
    {
        return self.on.is_some();
    }

    /// What is typed into the phone, and the same as squares for its camera.
    pub(crate) fn address(&self) -> Option<(String, Option<&QrCode>)>
    {
        let on = self.on.as_ref()?;
        return Some((on.page.address(), on.code.as_ref()));
    }

    /// Whether a phone has asked at all, and whether one looks at the map now.
    pub(crate) fn has_been_seen(&self) -> (bool, bool)
    {
        let ago = self.on.as_ref().and_then(|on| return on.page.asked_ago());
        return (ago.is_some(), ago.is_some_and(|ago| return ago < LOOKED));
    }

    /// Switch it on or off. Each time it gets another address.
    pub(crate) fn turn(&mut self, is_wanted: bool)
    {
        (self.on, self.error) = (None, None);
        if !is_wanted
        {
            return;
        }
        let Some(own) = own_address() else
        {
            self.error = Some("This PC is in no home network now.".to_string());
            return;
        };
        self.open_at(own);
    }

    /// The page as nobody but this PC can see it, for a picture of the window.
    pub(super) fn open_for_this_pc(&mut self) -> Option<String>
    {
        self.open_at(std::net::Ipv4Addr::LOCALHOST);
        return self.address().map(|(address, _)| return address);
    }

    fn open_at(&mut self, own: std::net::Ipv4Addr)
    {
        match PhoneMap::open(own)
        {
            Ok(page) =>
            {
                let code = qr_code(&page.address());
                self.on = Some(SwitchedOn {
                    page,
                    code,
                    city: None,
                    city_coming: None,
                    icons: None,
                    icons_coming: None,
                    numbers: BTreeMap::new(),
                    told: None,
                });
            }
            Err(err) => self.error = Some(format!("The page could not be opened: {err}")),
        }
    }
}

impl SwitchedOn
{
    fn follow_city(&mut self, context: &egui::Context, map: &ShownMap)
    {
        let Some(picture) = &map.picture else
        {
            return;
        };
        if !self.city.as_ref().is_some_and(|city| return Arc::ptr_eq(city, picture))
        {
            self.city = Some(Arc::clone(picture));
            let picture = Arc::clone(picture);
            self.city_coming = Some(beside(context, move || return crate::map_file::picture_in_memory(&picture, LONGEST)));
        }
        match arrived(&mut self.city_coming)
        {
            Some(Ok(bytes)) => self.page.show_picture(Picture { bytes, format: PictureFormat::Jpeg }),
            Some(Err(err)) => log_warn!("the picture of the map for a phone: {err}"),
            None => {}
        }
    }

    fn follow_icons(&mut self, context: &egui::Context, map: &ShownMap, are_hidden: bool)
    {
        let wanted = map.icons.as_ref().filter(|_| return !are_hidden);
        if self.icons.as_ref() != wanted
        {
            self.icons = wanted.cloned();
            self.icons_coming = self.icons.clone().map(|source| {
                return beside(context, move || {
                    let icons = source.pictures()?.into_iter();
                    return icons.map(|(name, image)| return Ok((name, png_of(&image)?))).collect();
                });
            });
            self.take_icons(Vec::new());
        }
        match arrived(&mut self.icons_coming)
        {
            Some(Ok(icons)) => self.take_icons(icons),
            // Then the kinds have the signs of the manager.
            Some(Err(err)) => log_warn!("the icons of the map for a phone: {err}"),
            None => {}
        }
    }

    fn take_icons(&mut self, icons: Vec<(String, Vec<u8>)>)
    {
        self.numbers = icons.iter().enumerate().map(|(number, (name, _))| return (name.clone(), number)).collect();
        self.page.show_icons(icons.into_iter().map(|(_, bytes)| return Picture { bytes, format: PictureFormat::Png }).collect());
        self.told = None;
    }

    fn follow_places(&mut self, panel: &MapPanelState, map: &Arc<ShownMap>, title: &str)
    {
        let is_told = self.told.as_ref().is_some_and(|(told, when)| return Arc::ptr_eq(told, map) && when.elapsed() < AGAIN);
        if is_told
        {
            return;
        }
        self.told = Some((Arc::clone(map), Instant::now()));
        if let Err(err) = self.page.show_places(&phone_places(panel, map, title, &self.numbers))
        {
            log_warn!("the places of the map for a phone: {err}");
        }
    }

    fn follow(&mut self, context: &egui::Context, panel: &MapPanelState, title: &str)
    {
        let Some(map) = &panel.map else
        {
            self.page.show_now(Now::default());
            return;
        };
        self.follow_city(context, map);
        self.follow_icons(context, map, panel.icons_hidden);
        self.follow_places(panel, map, title);
        if let Err(err) = self.page.show_way(way_on(panel, map).as_ref())
        {
            log_warn!("the way on the map for a phone: {err}");
        }
        self.page.show_now(Now { player: player_on(panel, map), unsaved: map.model.beside_save.map_or(0, |beside| return beside.not_saved) });
    }
}

/// Where the player is in the running game, else where they saved.
#[allow(clippy::arithmetic_side_effects)]
fn player_on(panel: &MapPanelState, map: &ShownMap) -> Option<Player>
{
    let Some(mark) = panel.live.mark() else
    {
        let saved = map.model.players.first()?;
        return Some(Player { at: map.place_of(saved.world)?.into(), world: saved.world, ..Player::default() });
    };
    let turned = mark.forward.and_then(|[ahead_x, ahead_y]| {
        let [x, y] = mark.world;
        let (here, there) = (map.place_of(mark.world)?, map.place_of([x + ahead_x, y + ahead_y])?);
        let way = (there - here) * map.picture_size()?;
        return Some(way.x.atan2(-way.y).to_degrees().rem_euclid(360.0)).filter(|turned| return turned.is_finite());
    });
    return Some(Player { at: map.place_of(mark.world)?.into(), world: mark.world, turned, is_inside: mark.is_inside, is_live: true });
}

/// The way to the next stop of the planned route.
fn way_on(panel: &MapPanelState, map: &ShownMap) -> Option<Way>
{
    let route = panel.route.as_ref()?;
    let stop = route.next_stop()?;
    let first = map.marker(stop.first_item()?)?;
    let others = stop.missing.len().saturating_sub(1);
    let leg = route.next_leg();
    let line = leg.into_iter().flat_map(|leg| return leg.line.iter()).filter_map(|world| return Some(map.place_of(*world)?.into()));
    return Some(Way {
        name: if others == 0 { first.item_name.clone() } else { format!("{} and {others} more", first.item_name) },
        at: map.place_of(stop.world)?.into(),
        world: stop.world,
        kind: map.model.progress.categories.iter().position(|category| return category.id == first.category),
        distance: leg.and_then(|leg| return distance_in_words(leg.length, map.model.layout.routes.is_in_metres)),
        line: line.collect(),
        stops: route.way_ahead().count(),
    });
}

impl ManagerWindow
{
    /// Keep the map on the phone up to date, also while nothing of this window can be seen.
    pub(super) fn tick_phone_map(&mut self, context: &egui::Context)
    {
        if std::mem::take(&mut self.map_panel.phone_wanted)
        {
            self.phone_map.is_card_open = !self.phone_map.is_card_open;
        }
        self.map_panel.live.is_looked_at_elsewhere = self.phone_map.is_on();
        if !self.phone_map.is_on()
        {
            return;
        }
        if is_out_of_sight(context)
        {
            self.follow_where_the_player_is(context);
        }
        self.follow_map(context);
        let title = self.name_of_game(context);
        if let Some(on) = &mut self.phone_map.on
        {
            on.follow(context, &self.map_panel, &title);
        }
        if self.phone_map.has_been_seen().1
        {
            context.request_repaint_after(STEP);
        }
    }
}

#[cfg(test)]
mod tests;
