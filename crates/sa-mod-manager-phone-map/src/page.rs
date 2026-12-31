//! What there is to see, and under which paths. There are no others.

use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;

use super::content::{Now, Picture};
use super::request::Request;

const HTML: &str = include_str!("../page/map.html");
const STYLE: &str = include_str!("../page/map.css");
const SCRIPT: &str = include_str!("../page/map.js");
const MANIFEST: &str = include_str!("../page/manifest.webmanifest");
const ICON_192: &[u8] = include_bytes!("../page/icon-192.png");
const ICON_512: &[u8] = include_bytes!("../page/icon-512.png");
const ICON_MASKABLE: &[u8] = include_bytes!("../page/icon-maskable-512.png");
const APPLE_TOUCH_ICON: &[u8] = include_bytes!("../page/apple-touch-icon.png");

const JSON: &str = "application/json";

/// A program that asks this often is no page that shows a map.
const MOST_IN_A_SECOND: usize = 120;

/// What goes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Answer
{
    pub(crate) status: Status,
    pub(crate) mime: &'static str,
    pub(crate) body: Arc<Vec<u8>>,
    /// The phone can keep it: something else has another path.
    pub(crate) is_kept: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status
{
    Fine,
    NotThere,
    OnlyLooking,
    TooOften,
}

impl Status
{
    pub(crate) fn line(self) -> &'static str
    {
        return match self
        {
            Self::Fine => "200 OK",
            Self::NotThere => "404 Not Found",
            Self::OnlyLooking => "405 Method Not Allowed",
            Self::TooOften => "429 Too Many Requests",
        };
    }
}

impl Answer
{
    /// An answer without a word.
    pub(crate) fn empty(status: Status) -> Self
    {
        return Self { status, mime: "text/plain", body: Arc::default(), is_kept: false };
    }

    fn of(body: Arc<Vec<u8>>, mime: &'static str, is_kept: bool) -> Self
    {
        return Self { status: Status::Fine, mime, body, is_kept };
    }
}

/// Something that is sent, with a number that is another one whenever it is.
#[derive(Default)]
struct Numbered
{
    number: u32,
    body: Arc<Vec<u8>>,
    mime: &'static str,
}

impl Numbered
{
    fn set(&mut self, body: Vec<u8>, mime: &'static str)
    {
        if *self.body != body || self.number == 0
        {
            *self = Self { number: self.number.wrapping_add(1).max(1), body: Arc::new(body), mime };
        }
    }

    fn answer(&self, is_kept: bool) -> Option<Answer>
    {
        return (self.number > 0).then(|| return Answer::of(Arc::clone(&self.body), self.mime, is_kept));
    }
}

#[derive(Default)]
struct Content
{
    picture: Numbered,
    places: Numbered,
    way: Numbered,
    icons: Vec<Picture>,
    icons_number: u32,
    now: Now,
}

/// The answer to what is asked for all the time. The numbers say what else is new.
#[derive(Serialize)]
struct NowAndNumbers<'a>
{
    picture: u32,
    places: u32,
    way: u32,
    icons: u32,
    #[serde(flatten)]
    now: &'a Now,
}

/// The requests of the second that began then.
struct Lately
{
    since: Instant,
    count: usize,
}

/// What a phone sees, and whether one looks.
pub(crate) struct Shown
{
    /// The beginning of every path.
    front: String,
    content: Mutex<Content>,
    asked: Mutex<Option<Instant>>,
    lately: Mutex<Lately>,
    pub(crate) is_over: AtomicBool,
    pub(crate) lines: AtomicUsize,
}

fn locked<Thing>(thing: &Mutex<Thing>) -> MutexGuard<'_, Thing>
{
    return thing.lock().unwrap_or_else(PoisonError::into_inner);
}

impl Shown
{
    pub(crate) fn new(key: &str) -> Self
    {
        return Self {
            front: format!("/{key}/"),
            content: Mutex::default(),
            asked: Mutex::default(),
            lately: Mutex::new(Lately { since: Instant::now(), count: 0 }),
            is_over: AtomicBool::new(false),
            lines: AtomicUsize::new(0),
        };
    }

    pub(crate) fn set_picture(&self, picture: Picture)
    {
        locked(&self.content).picture.set(picture.bytes, picture.format.mime());
    }

    pub(crate) fn set_icons(&self, icons: Vec<Picture>)
    {
        let mut content = locked(&self.content);
        if content.icons != icons
        {
            content.icons_number = content.icons_number.wrapping_add(1);
            content.icons = icons;
        }
    }

    pub(crate) fn set_places(&self, places: Vec<u8>)
    {
        locked(&self.content).places.set(places, JSON);
    }

    pub(crate) fn set_way(&self, way: Vec<u8>)
    {
        locked(&self.content).way.set(way, JSON);
    }

    pub(crate) fn set_now(&self, now: Now)
    {
        locked(&self.content).now = now;
    }

    pub(crate) fn asked_ago(&self) -> Option<Duration>
    {
        return locked(&self.asked).map(|asked| return asked.elapsed());
    }

    /// Whether this is one request too many within a second.
    fn is_too_often(&self) -> bool
    {
        let mut lately = locked(&self.lately);
        if lately.since.elapsed() >= Duration::from_secs(1)
        {
            *lately = Lately { since: Instant::now(), count: 0 };
        }
        lately.count = lately.count.saturating_add(1);
        return lately.count > MOST_IN_A_SECOND;
    }

    pub(crate) fn answer(&self, request: &Request) -> Answer
    {
        if self.is_too_often()
        {
            return Answer::empty(Status::TooOften);
        }
        // Without the key nothing is said, not even that something else would be right.
        let Some(name) = request.path.strip_prefix(&self.front) else
        {
            return Answer::empty(Status::NotThere);
        };
        if !request.is_get
        {
            return Answer::empty(Status::OnlyLooking);
        }
        let found = self.find(name);
        if found.is_some()
        {
            *locked(&self.asked) = Some(Instant::now());
        }
        return found.unwrap_or_else(|| return Answer::empty(Status::NotThere));
    }

    fn find(&self, name: &str) -> Option<Answer>
    {
        let text = |text: &str, mime: &'static str| return Some(Answer::of(Arc::new(text.as_bytes().to_vec()), mime, false));
        let bytes = |bytes: &[u8], mime: &'static str| return Some(Answer::of(Arc::new(bytes.to_vec()), mime, false));
        return match name
        {
            "" => text(HTML, "text/html; charset=utf-8"),
            "map.css" => text(STYLE, "text/css; charset=utf-8"),
            "map.js" => text(SCRIPT, "text/javascript; charset=utf-8"),
            "manifest.webmanifest" => text(MANIFEST, "application/manifest+json"),
            "icon-192.png" => bytes(ICON_192, "image/png"),
            "icon-512.png" => bytes(ICON_512, "image/png"),
            "icon-maskable-512.png" => bytes(ICON_MASKABLE, "image/png"),
            "apple-touch-icon.png" => bytes(APPLE_TOUCH_ICON, "image/png"),
            "picture" => locked(&self.content).picture.answer(true),
            "places.json" => locked(&self.content).places.answer(false),
            "way.json" => locked(&self.content).way.answer(false),
            "now.json" => self.now(),
            _ => self.icon(name),
        };
    }

    fn now(&self) -> Option<Answer>
    {
        let content = locked(&self.content);
        let told = NowAndNumbers {
            picture: content.picture.number,
            places: content.places.number,
            way: content.way.number,
            icons: content.icons_number,
            now: &content.now,
        };
        let body = serde_json::to_vec(&told).ok()?;
        return Some(Answer::of(Arc::new(body), JSON, false));
    }

    fn icon(&self, name: &str) -> Option<Answer>
    {
        let number: usize = name.strip_prefix("icon/")?.parse().ok()?;
        let content = locked(&self.content);
        let icon = content.icons.get(number)?;
        return Some(Answer::of(Arc::new(icon.bytes.clone()), icon.format.mime(), true));
    }
}
