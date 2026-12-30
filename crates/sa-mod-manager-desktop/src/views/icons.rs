//! The icons of the window, drawn as lines: they are sharp at every size and
//! need no font. Each is described on a square of 24 by 24.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Shape, Stroke, Vec2, pos2, vec2};
use super::hint::{Explained, Said};
use super::super::theme::{self, colors};

const GRID: f32 = 24.0;

/// The thickness of a line on the grid.
const LINE: f32 = 2.0;

/// A part of a circle is drawn with straight pieces. It has so many times the root of its
/// radius for a whole turn, so no corner stands out by a tenth of a point at any size.
const ARC_FINENESS: f32 = 14.0;
const FEWEST_ARC_PIECES: f32 = 8.0;

/// The side of an icon in a line of text, and of the button around one.
pub(super) const ICON_SIDE: f32 = 16.0;
pub(super) const ICON_BUTTON_SIDE: f32 = 28.0;

/// One stroke of an icon.
enum Part
{
    Path(&'static [[f32; 2]]),
    /// A path that ends where it started.
    Loop(&'static [[f32; 2]]),
    Filled(&'static [[f32; 2]]),
    /// The same for a shape that is not convex, but is seen whole from its middle.
    Solid(&'static [[f32; 2]]),
    /// A circle by its middle and its radius.
    Ring(f32, f32, f32),
    Dot(f32, f32, f32),
    /// A part of a circle, from and to in turns, clockwise from the right.
    Arc { middle: [f32; 2], radius: f32, from: f32, to: f32 },
}

/// The corners of a star, from the one at its top.
const STAR: &[[f32; 2]] = &[
    [12.0, 3.1], [14.35, 9.46], [21.13, 9.73], [15.8, 13.94], [17.64, 20.47], [12.0, 16.7], [6.36, 20.47], [8.2, 13.94], [2.87, 9.73], [9.65, 9.46],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon
{
    Advice,
    Overview,
    Content,
    Sliders,
    Import,
    Play,
    Pause,
    Forward,
    Library,
    Telemetry,
    Health,
    Saves,
    Completion,
    Map,
    Game,
    Search,
    Close,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    More,
    Plus,
    Minus,
    WholeMap,
    Globe,
    /// A block that is seen from above one of its corners.
    Block,
    Area,
    Sun,
    Moon,
    Reload,
    Pin,
    Route,
    Clock,
    Flag,
    Award,
    Eye,
    EyeOff,
    Folder,
    File,
    Grip,
    Check,
    Locate,
    Person,
    Export,
    Sidebar,
    Remove,
    Edit,
    Warning,
    Copy,
    OpenAll,
    CloseAll,
    /// Which of several things stands first.
    Order,
    /// Something to read.
    Text,
    /// Something that opens in the browser.
    Link,
    Undo,
    Redo,
    Lock,
    LockOpen,
    /// Something is kept safe; a lock says that it is not open yet.
    Shield,
    Power,
    Dumbbell,
    Star,
    StarFilled,
    /// The parts of a city, one of them shaded.
    Districts,
    /// A small window in the corner of a large one.
    SmallWindow,
    /// A window over another.
    Above,
    Phone,
    /// The rows of a file seen as bytes.
    Bytes,
    /// A chip with its legs.
    Memory,
    /// The keys that do something in the game.
    Keyboard,
    /// A question mark, for what explains.
    Help,
}

impl Icon
{
    fn parts(self) -> &'static [Part]
    {
        use Part::{Arc, Dot, Filled, Loop, Path, Ring, Solid};
        return match self
        {
            Icon::Overview => &[
                Path(&[[3.0, 11.0], [12.0, 3.5], [21.0, 11.0]]),
                Path(&[[5.5, 9.5], [5.5, 20.0], [18.5, 20.0], [18.5, 9.5]]),
                Path(&[[10.0, 20.0], [10.0, 14.0], [14.0, 14.0], [14.0, 20.0]]),
            ],
            Icon::Content => &[
                // The sign of the program has the same lines.
                Loop(sa_mod_manager_logo::UPPER),
                Path(sa_mod_manager_logo::MIDDLE),
                Path(sa_mod_manager_logo::LOWER),
            ],
            Icon::Sliders => &[
                Path(&[[4.0, 6.0], [20.0, 6.0]]),
                Path(&[[4.0, 12.0], [20.0, 12.0]]),
                Path(&[[4.0, 18.0], [20.0, 18.0]]),
                Dot(9.0, 6.0, 2.6),
                Dot(15.5, 12.0, 2.6),
                Dot(7.5, 18.0, 2.6),
            ],
            Icon::Import => &[
                Path(&[[12.0, 3.0], [12.0, 15.0]]),
                Path(&[[7.0, 10.3], [12.0, 15.3], [17.0, 10.3]]),
                Path(&[[4.0, 16.0], [4.0, 20.5], [20.0, 20.5], [20.0, 16.0]]),
            ],
            Icon::Play => &[Filled(&[[7.0, 4.0], [20.0, 12.0], [7.0, 20.0]])],
            Icon::Pause => &[Filled(&[[6.5, 4.5], [10.0, 4.5], [10.0, 19.5], [6.5, 19.5]]), Filled(&[[14.0, 4.5], [17.5, 4.5], [17.5, 19.5], [14.0, 19.5]])],
            Icon::Forward => &[Filled(&[[4.0, 5.5], [12.5, 12.0], [4.0, 18.5]]), Filled(&[[12.5, 5.5], [21.0, 12.0], [12.5, 18.5]])],
            Icon::Library => &[
                Loop(&[[4.0, 4.0], [10.0, 4.0], [10.0, 10.0], [4.0, 10.0]]),
                Loop(&[[14.0, 4.0], [20.0, 4.0], [20.0, 10.0], [14.0, 10.0]]),
                Loop(&[[4.0, 14.0], [10.0, 14.0], [10.0, 20.0], [4.0, 20.0]]),
                Loop(&[[14.0, 14.0], [20.0, 14.0], [20.0, 20.0], [14.0, 20.0]]),
            ],
            Icon::Telemetry => &[
                Path(&[[5.0, 20.0], [5.0, 12.0]]),
                Path(&[[12.0, 20.0], [12.0, 4.0]]),
                Path(&[[19.0, 20.0], [19.0, 9.0]]),
            ],
            Icon::Health => &[Path(&[[2.5, 12.0], [7.0, 12.0], [10.0, 4.5], [14.0, 19.5], [17.0, 12.0], [21.5, 12.0]])],
            Icon::Saves => &[
                Loop(&[[4.0, 4.0], [16.0, 4.0], [20.0, 8.0], [20.0, 20.0], [4.0, 20.0]]),
                Path(&[[8.0, 4.0], [8.0, 9.0], [15.0, 9.0], [15.0, 4.0]]),
                Path(&[[7.5, 20.0], [7.5, 14.0], [16.5, 14.0], [16.5, 20.0]]),
            ],
            Icon::Completion => &[Ring(12.0, 12.0, 9.0), Path(&[[7.8, 12.3], [10.9, 15.3], [16.3, 9.2]])],
            Icon::Map => &[
                Loop(&[
                    [3.0, 6.0], [9.0, 3.5], [15.0, 6.0], [21.0, 3.5], [21.0, 18.0], [15.0, 20.5], [9.0, 18.0], [3.0, 20.5],
                ]),
                Path(&[[9.0, 3.5], [9.0, 18.0]]),
                Path(&[[15.0, 6.0], [15.0, 20.5]]),
            ],
            Icon::Game => &[
                Loop(&[
                    [7.0, 6.5], [17.0, 6.5], [20.3, 9.5], [22.0, 17.0], [19.3, 18.8], [15.5, 15.3], [8.5, 15.3], [4.7, 18.8],
                    [2.0, 17.0], [3.7, 9.5],
                ]),
                Path(&[[8.3, 9.2], [8.3, 12.8]]),
                Path(&[[6.5, 11.0], [10.1, 11.0]]),
                Dot(15.0, 11.0, 1.3),
                Dot(18.0, 11.0, 1.3),
            ],
            Icon::Search => &[Ring(10.5, 10.5, 6.5), Path(&[[15.5, 15.5], [21.0, 21.0]])],
            Icon::Close => &[Path(&[[6.0, 6.0], [18.0, 18.0]]), Path(&[[18.0, 6.0], [6.0, 18.0]])],
            // A light bulb.
            Icon::Advice => &[
                Arc { middle: [12.0, 9.5], radius: 5.7, from: 0.36, to: 1.14 },
                Path(&[[8.4, 13.8], [9.6, 16.6], [14.4, 16.6], [15.6, 13.8]]),
                Path(&[[10.2, 19.6], [13.8, 19.6]]),
            ],
            Icon::ChevronLeft => &[Path(&[[15.0, 5.5], [8.5, 12.0], [15.0, 18.5]])],
            Icon::ChevronRight => &[Path(&[[9.0, 5.5], [15.5, 12.0], [9.0, 18.5]])],
            Icon::ChevronDown => &[Path(&[[5.5, 9.0], [12.0, 15.5], [18.5, 9.0]])],
            Icon::ChevronUp => &[Path(&[[5.5, 15.0], [12.0, 8.5], [18.5, 15.0]])],
            Icon::More => &[Dot(5.0, 12.0, 1.8), Dot(12.0, 12.0, 1.8), Dot(19.0, 12.0, 1.8)],
            Icon::Plus => &[Path(&[[12.0, 5.0], [12.0, 19.0]]), Path(&[[5.0, 12.0], [19.0, 12.0]])],
            Icon::Minus => &[Path(&[[5.0, 12.0], [19.0, 12.0]])],
            Icon::WholeMap => &[
                Path(&[[4.0, 9.0], [4.0, 4.0], [9.0, 4.0]]),
                Path(&[[15.0, 4.0], [20.0, 4.0], [20.0, 9.0]]),
                Path(&[[20.0, 15.0], [20.0, 20.0], [15.0, 20.0]]),
                Path(&[[9.0, 20.0], [4.0, 20.0], [4.0, 15.0]]),
            ],
            Icon::Area => &[
                Loop(&[[3.5, 3.5], [20.5, 3.5], [20.5, 20.5], [3.5, 20.5]]),
                Path(&[[8.0, 16.0], [16.0, 8.0]]),
                Path(&[[11.6, 8.0], [16.0, 8.0], [16.0, 12.4]]),
                Path(&[[12.4, 16.0], [8.0, 16.0], [8.0, 11.6]]),
            ],
            Icon::Globe => &[
                Ring(12.0, 12.0, 9.0),
                Path(&[[3.4, 9.0], [20.6, 9.0]]),
                Path(&[[3.4, 15.0], [20.6, 15.0]]),
                Loop(&[
                    [12.0, 3.0], [14.2, 5.2], [15.6, 8.4], [16.0, 12.0], [15.6, 15.6], [14.2, 18.8], [12.0, 21.0],
                    [9.8, 18.8], [8.4, 15.6], [8.0, 12.0], [8.4, 8.4], [9.8, 5.2],
                ]),
            ],
            Icon::Block => &[
                Loop(&[[12.0, 3.0], [20.0, 7.4], [20.0, 16.6], [12.0, 21.0], [4.0, 16.6], [4.0, 7.4]]),
                Path(&[[4.0, 7.4], [12.0, 11.8], [20.0, 7.4]]),
                Path(&[[12.0, 11.8], [12.0, 21.0]]),
            ],
            Icon::Sun => &[
                Ring(12.0, 12.0, 4.0),
                Path(&[[12.0, 2.0], [12.0, 4.5]]),
                Path(&[[12.0, 19.5], [12.0, 22.0]]),
                Path(&[[2.0, 12.0], [4.5, 12.0]]),
                Path(&[[19.5, 12.0], [22.0, 12.0]]),
                Path(&[[4.9, 4.9], [6.7, 6.7]]),
                Path(&[[17.3, 17.3], [19.1, 19.1]]),
                Path(&[[4.9, 19.1], [6.7, 17.3]]),
                Path(&[[17.3, 6.7], [19.1, 4.9]]),
            ],
            Icon::Moon => &[Loop(&[
                [12.3, 3.5], [9.0, 4.3], [5.9, 6.7], [4.0, 10.2], [4.0, 14.0], [5.8, 17.5], [9.0, 19.8], [12.8, 20.4], [16.6, 19.2],
                [19.4, 16.5], [20.5, 13.2], [18.0, 14.3], [15.0, 14.1], [12.2, 12.6], [10.5, 10.0], [10.3, 7.0],
            ])],
            Icon::Reload => &[
                Arc { middle: [12.0, 13.0], radius: 7.8, from: -0.05, to: 0.75 },
                Path(&[[9.0, 1.8], [12.6, 5.2], [9.0, 8.6]]),
            ],
            Icon::Pin => &[
                Loop(&[
                    [12.0, 21.5], [6.3, 14.2], [5.0, 10.0], [6.0, 6.3], [8.8, 3.8], [12.0, 3.0], [15.2, 3.8], [18.0, 6.3], [19.0, 10.0],
                    [17.7, 14.2],
                ]),
                Ring(12.0, 10.0, 2.6),
            ],
            Icon::Route => &[
                Ring(5.5, 18.5, 2.5),
                Ring(18.5, 5.5, 2.5),
                Path(&[
                    [8.0, 18.5], [15.0, 18.5], [17.8, 17.0], [17.8, 13.8], [15.0, 12.0], [9.0, 12.0], [6.2, 10.2], [6.2, 7.0],
                    [9.0, 5.5], [16.0, 5.5],
                ]),
            ],
            Icon::Help => &[
                Ring(12.0, 12.0, 9.0),
                Path(&[[9.3, 9.6], [9.8, 8.1], [11.1, 7.2], [12.7, 7.2], [14.1, 8.1], [14.6, 9.6], [14.0, 11.1], [12.6, 12.2], [12.0, 13.2], [12.0, 13.9]]),
                Dot(12.0, 16.8, 1.1),
            ],
            Icon::Clock => &[Ring(12.0, 12.0, 9.0), Path(&[[12.0, 6.8], [12.0, 12.0], [15.6, 14.2]])],
            Icon::Dumbbell => &[
                Path(&[[6.6, 5.4], [6.6, 18.6]]), Path(&[[17.4, 5.4], [17.4, 18.6]]),
                Path(&[[2.8, 8.6], [2.8, 15.4]]), Path(&[[21.2, 8.6], [21.2, 15.4]]),
                Path(&[[6.6, 12.0], [17.4, 12.0]]),
            ],
            Icon::Star => &[Loop(STAR)],
            Icon::StarFilled => &[Solid(STAR)],
            Icon::Districts => &[
                Solid(&[[3.5, 5.0], [13.0, 3.5], [11.0, 11.5], [12.0, 20.5], [3.5, 18.5]]),
                Loop(&[[3.5, 5.0], [13.0, 3.5], [20.5, 6.0], [20.5, 18.0], [12.0, 20.5], [3.5, 18.5]]),
                Path(&[[13.0, 3.5], [11.0, 11.5], [12.0, 20.5]]),
                Path(&[[11.0, 11.5], [20.5, 13.0]]),
            ],
            Icon::Award => &[
                Ring(12.0, 9.0, 6.2),
                Path(&[[8.4, 14.2], [6.8, 21.5], [12.0, 18.4], [17.2, 21.5], [15.6, 14.2]]),
            ],
            Icon::Flag => &[Path(&[[5.5, 21.5], [5.5, 3.5], [19.0, 3.5], [15.8, 8.0], [19.0, 12.5], [5.5, 12.5]])],
            Icon::Eye => &[
                Loop(&[
                    [2.0, 12.0], [5.0, 8.0], [8.5, 5.9], [12.0, 5.2], [15.5, 5.9], [19.0, 8.0], [22.0, 12.0], [19.0, 16.0],
                    [15.5, 18.1], [12.0, 18.8], [8.5, 18.1], [5.0, 16.0],
                ]),
                Ring(12.0, 12.0, 3.0),
            ],
            Icon::EyeOff => &[
                Path(&[[2.0, 12.0], [5.0, 8.0], [8.5, 5.9], [12.0, 5.2], [15.5, 5.9], [19.0, 8.0], [22.0, 12.0]]),
                Path(&[[4.0, 20.0], [20.0, 4.0]]),
            ],
            Icon::File => &[
                Loop(&[[5.5, 3.0], [13.5, 3.0], [18.5, 8.0], [18.5, 21.0], [5.5, 21.0]]),
                Path(&[[13.5, 3.0], [13.5, 8.0], [18.5, 8.0]]),
            ],
            Icon::Folder => &[Loop(&[[3.0, 5.5], [9.0, 5.5], [11.5, 8.0], [21.0, 8.0], [21.0, 19.5], [3.0, 19.5]])],
            Icon::Grip => &[
                Dot(9.0, 5.5, 1.6),
                Dot(15.0, 5.5, 1.6),
                Dot(9.0, 12.0, 1.6),
                Dot(15.0, 12.0, 1.6),
                Dot(9.0, 18.5, 1.6),
                Dot(15.0, 18.5, 1.6),
            ],
            Icon::Check => &[Path(&[[4.5, 12.5], [9.7, 17.7], [19.8, 6.8]])],
            Icon::Person => &[
                Ring(12.0, 8.0, 4.2),
                Path(&[[4.4, 20.6], [5.2, 17.6], [7.6, 15.6], [12.0, 14.8], [16.4, 15.6], [18.8, 17.6], [19.6, 20.6]]),
            ],
            Icon::Locate => &[
                Ring(12.0, 12.0, 6.5),
                Dot(12.0, 12.0, 2.2),
                Path(&[[12.0, 2.0], [12.0, 5.5]]),
                Path(&[[12.0, 18.5], [12.0, 22.0]]),
                Path(&[[2.0, 12.0], [5.5, 12.0]]),
                Path(&[[18.5, 12.0], [22.0, 12.0]]),
            ],
            Icon::Export => &[
                Path(&[[12.0, 15.0], [12.0, 3.5]]),
                Path(&[[7.0, 8.2], [12.0, 3.2], [17.0, 8.2]]),
                Path(&[[4.0, 14.0], [4.0, 20.5], [20.0, 20.5], [20.0, 14.0]]),
            ],
            Icon::Sidebar => &[Loop(&[[3.0, 4.5], [21.0, 4.5], [21.0, 19.5], [3.0, 19.5]]), Path(&[[9.0, 4.5], [9.0, 19.5]])],
            Icon::Remove => &[
                Path(&[[4.0, 6.5], [20.0, 6.5]]),
                Path(&[[6.0, 6.5], [7.0, 20.5], [17.0, 20.5], [18.0, 6.5]]),
                Path(&[[9.0, 6.5], [9.0, 3.5], [15.0, 3.5], [15.0, 6.5]]),
            ],
            Icon::Edit => &[Loop(&[[4.0, 20.0], [5.0, 15.5], [16.0, 4.5], [19.5, 8.0], [8.5, 19.0]])],
            Icon::Warning => &[
                Loop(&[[12.0, 3.5], [21.8, 20.0], [2.2, 20.0]]),
                Path(&[[12.0, 9.5], [12.0, 14.3]]),
                Dot(12.0, 17.2, 1.2),
            ],
            Icon::Copy => &[
                Loop(&[[8.5, 8.5], [20.0, 8.5], [20.0, 20.0], [8.5, 20.0]]),
                Path(&[[4.5, 15.5], [4.5, 4.0], [15.5, 4.0]]),
            ],
            Icon::OpenAll => &[
                Path(&[[6.0, 9.0], [12.0, 3.5], [18.0, 9.0]]),
                Path(&[[6.0, 15.0], [12.0, 20.5], [18.0, 15.0]]),
            ],
            Icon::CloseAll => &[
                Path(&[[6.0, 3.5], [12.0, 9.0], [18.0, 3.5]]),
                Path(&[[6.0, 20.5], [12.0, 15.0], [18.0, 20.5]]),
            ],
            Icon::Order => &[Path(&[[4.0, 6.0], [20.0, 6.0]]), Path(&[[4.0, 12.0], [15.0, 12.0]]), Path(&[[4.0, 18.0], [10.0, 18.0]])],
            Icon::Text => &[
                Loop(&[[5.0, 3.5], [14.5, 3.5], [19.0, 8.0], [19.0, 20.5], [5.0, 20.5]]),
                Path(&[[8.5, 11.5], [15.5, 11.5]]),
                Path(&[[8.5, 15.8], [15.5, 15.8]]),
            ],
            Icon::Link => &[
                Path(&[[10.0, 5.0], [4.0, 5.0], [4.0, 20.0], [19.0, 20.0], [19.0, 14.0]]),
                Path(&[[11.0, 13.0], [20.0, 4.0]]),
                Path(&[[14.0, 3.8], [20.2, 3.8], [20.2, 10.0]]),
            ],
            Icon::Undo => &[
                Path(&[[9.0, 4.0], [4.0, 9.0], [9.0, 14.0]]),
                Path(&[[4.0, 9.0], [14.5, 9.0]]),
                Arc { middle: [14.5, 14.2], radius: 5.2, from: -0.25, to: 0.25 },
                Path(&[[14.5, 19.4], [9.0, 19.4]]),
            ],
            Icon::Redo => &[
                Path(&[[15.0, 4.0], [20.0, 9.0], [15.0, 14.0]]),
                Path(&[[20.0, 9.0], [9.5, 9.0]]),
                Arc { middle: [9.5, 14.2], radius: 5.2, from: 0.25, to: 0.75 },
                Path(&[[9.5, 19.4], [15.0, 19.4]]),
            ],
            Icon::SmallWindow => &[
                Path(&[[9.5, 19.0], [3.0, 19.0], [3.0, 5.0], [21.0, 5.0], [21.0, 9.5]]),
                Loop(&[[13.0, 13.0], [21.0, 13.0], [21.0, 20.0], [13.0, 20.0]]),
            ],
            Icon::Above => &[
                Path(&[[8.0, 16.0], [3.5, 16.0], [3.5, 3.5], [16.0, 3.5], [16.0, 8.0]]),
                Solid(&[[8.5, 8.5], [20.5, 8.5], [20.5, 20.5], [8.5, 20.5]]),
            ],
            Icon::Phone => &[
                Loop(&[[8.2, 2.5], [15.8, 2.5], [17.3, 4.0], [17.3, 20.0], [15.8, 21.5], [8.2, 21.5], [6.7, 20.0], [6.7, 4.0]]),
                Path(&[[10.8, 18.3], [13.2, 18.3]]),
            ],
            Icon::Bytes => &[
                Loop(&[[4.0, 5.0], [8.5, 5.0], [8.5, 11.0], [4.0, 11.0]]),
                Path(&[[13.5, 5.0], [13.5, 11.0]]),
                Loop(&[[16.5, 5.0], [21.0, 5.0], [21.0, 11.0], [16.5, 11.0]]),
                Path(&[[5.5, 14.0], [5.5, 20.0]]),
                Loop(&[[9.0, 14.0], [13.5, 14.0], [13.5, 20.0], [9.0, 20.0]]),
                Path(&[[18.5, 14.0], [18.5, 20.0]]),
            ],
            Icon::Keyboard => &[
                Loop(&[[3.0, 6.5], [21.0, 6.5], [21.0, 17.5], [3.0, 17.5]]),
                Dot(6.8, 10.2, 1.0),
                Dot(10.3, 10.2, 1.0),
                Dot(13.7, 10.2, 1.0),
                Dot(17.2, 10.2, 1.0),
                Path(&[[8.0, 14.2], [16.0, 14.2]]),
            ],
            Icon::Memory => &[
                Loop(&[[6.5, 6.5], [17.5, 6.5], [17.5, 17.5], [6.5, 17.5]]),
                Path(&[[9.5, 3.0], [9.5, 6.5]]),
                Path(&[[14.5, 3.0], [14.5, 6.5]]),
                Path(&[[9.5, 17.5], [9.5, 21.0]]),
                Path(&[[14.5, 17.5], [14.5, 21.0]]),
                Path(&[[3.0, 9.5], [6.5, 9.5]]),
                Path(&[[3.0, 14.5], [6.5, 14.5]]),
                Path(&[[17.5, 9.5], [21.0, 9.5]]),
                Path(&[[17.5, 14.5], [21.0, 14.5]]),
            ],
            Icon::Lock => &[
                Loop(&[[5.5, 11.0], [18.5, 11.0], [18.5, 20.5], [5.5, 20.5]]),
                Path(&[[8.5, 11.0], [8.5, 7.5]]),
                Arc { middle: [12.0, 7.5], radius: 3.5, from: 0.5, to: 1.0 },
                Path(&[[15.5, 7.5], [15.5, 11.0]]),
                Dot(12.0, 15.7, 1.4),
            ],
            Icon::Shield => &[
                Loop(&[[12.0, 2.8], [19.5, 5.5], [19.5, 11.5], [17.4, 16.6], [12.0, 21.2], [6.6, 16.6], [4.5, 11.5], [4.5, 5.5]]),
                Path(&[[8.6, 11.8], [11.1, 14.3], [15.6, 9.2]]),
            ],
            Icon::Power => &[
                Path(&[[12.0, 3.0], [12.0, 11.5]]),
                Arc { middle: [12.0, 13.0], radius: 7.6, from: 0.86, to: 1.64 },
            ],
            Icon::LockOpen => &[
                Loop(&[[5.5, 11.0], [18.5, 11.0], [18.5, 20.5], [5.5, 20.5]]),
                Path(&[[8.5, 11.0], [8.5, 6.0]]),
                Arc { middle: [12.0, 6.0], radius: 3.5, from: 0.5, to: 1.0 },
                Path(&[[15.5, 6.0], [15.5, 7.5]]),
                Dot(12.0, 15.7, 1.4),
            ],
        };
    }

    /// Draw the icon as a square of `side` around `center`.
    pub(crate) fn paint(self, painter: &egui::Painter, center: Pos2, side: f32, color: Color32)
    {
        let scale = side / GRID;
        let corner = pos2(center.x - side / 2.0, center.y - side / 2.0);
        let at = |x: f32, y: f32| return pos2(corner.x + x * scale, corner.y + y * scale);
        let place = |points: &[[f32; 2]]| return points.iter().map(|[x, y]| return at(*x, *y)).collect::<Vec<Pos2>>();
        let stroke = Stroke::new((LINE * scale).max(1.2), color);
        for part in self.parts()
        {
            match part
            {
                Part::Path(points) => painter.add(Shape::line(place(points), stroke)),
                Part::Loop(points) => painter.add(Shape::closed_line(place(points), stroke)),
                Part::Filled(points) => painter.add(Shape::convex_polygon(place(points), color, Stroke::NONE)),
                Part::Solid(points) =>
                {
                    painter.add(filled_from_its_middle(&place(points), color));
                    // Its edge is smooth, and its corners are round.
                    painter.add(Shape::closed_line(place(points), Stroke::new(LINE * scale * 0.5, color)))
                }
                Part::Ring(x, y, radius) => painter.circle_stroke(at(*x, *y), radius * scale, stroke),
                Part::Dot(x, y, radius) => painter.circle_filled(at(*x, *y), radius * scale, color),
                Part::Arc { middle: [x, y], radius, from, to } =>
                {
                    let points = arc(at(*x, *y), radius * scale, *from, *to);
                    painter.add(Shape::line(points, stroke))
                }
            };
        }
    }

    /// The icon in a line of text.
    pub(super) fn show(self, ui: &mut egui::Ui, side: f32, color: Color32) -> egui::Response
    {
        let (cell, response) = ui.allocate_exact_size(Vec2::splat(side), egui::Sense::hover());
        self.paint(ui.painter(), cell.center(), side, color);
        return response;
    }
}

/// The shape within these corners, which is seen whole from its middle.
fn filled_from_its_middle(corners: &[Pos2], color: Color32) -> Shape
{
    // cast: allow an icon has a handful of corners
    let count = corners.len() as u32;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(egui::Rect::from_points(corners).center(), color);
    for corner in corners
    {
        mesh.colored_vertex(*corner, color);
    }
    for (one, next) in (1..=count).zip((1..=count).cycle().skip(1))
    {
        mesh.add_triangle(0, one, next);
    }
    return Shape::mesh(mesh);
}

/// The points of a part of a circle, from and to in turns.
pub(super) fn arc(middle: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2>
{
    // cast: allow the number is a small whole one
    let pieces = ((to - from).abs() * ARC_FINENESS * radius.max(1.0).sqrt()).ceil().clamp(FEWEST_ARC_PIECES, f32::from(u8::MAX)) as u8;
    return (0..=pieces)
        .map(|piece| {
            let turn = from + (to - from) * f32::from(piece) / f32::from(pieces);
            let (sine, cosine) = (turn * std::f32::consts::TAU).sin_cos();
            return pos2(middle.x + cosine * radius, middle.y + sine * radius);
        })
        .collect();
}

/// A square button that is only an icon, with the hint that explains it. The name of
/// the hint is what a screen reader says.
pub(super) fn icon_button<'a>(ui: &mut egui::Ui, icon: Icon, said: impl Into<Said<'a>>) -> egui::Response
{
    return icon_toggle(ui, icon, said, false);
}

/// The same, drawn as chosen while `is_on`.
pub(super) fn icon_toggle<'a>(ui: &mut egui::Ui, icon: Icon, said: impl Into<Said<'a>>, is_on: bool) -> egui::Response
{
    let said = said.into();
    let (cell, response) = ui.allocate_exact_size(Vec2::splat(ICON_BUTTON_SIDE), egui::Sense::click());
    let colors = colors(ui);
    let is_enabled = ui.is_enabled();
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::Button, is_enabled, is_on, said.name()));
    let (fill, color) = if is_on
    {
        (colors.chosen, colors.accent)
    }
    else if response.is_pointer_button_down_on()
    {
        (colors.pressed, colors.text)
    }
    else if response.hovered() || response.has_focus()
    {
        (colors.hovered, colors.text)
    }
    else
    {
        (Color32::TRANSPARENT, colors.muted)
    };
    ui.painter().rect_filled(cell, CornerRadius::same(theme::CONTROL_CORNER), fill);
    icon.paint(ui.painter(), cell.center(), ICON_SIDE, color);
    return response.explained(said);
}

/// How much a button wants to be seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Weight
{
    /// The one thing to do here.
    Main,
    Plain,
}

/// A button with an icon before its words.
pub(crate) fn labeled_button(ui: &mut egui::Ui, icon: Icon, text: &str, weight: Weight) -> egui::Response
{
    let colors = colors(ui);
    let is_main = weight == Weight::Main;
    let font = if is_main { theme::strong_font(ui.style(), theme::BODY_SIZE) } else { egui::TextStyle::Button.resolve(ui.style()) };
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER);
    let gap = if text.is_empty() { 0.0 } else { 7.0 };
    let size = vec2(ICON_SIDE + gap + galley.size().x + 22.0, ICON_BUTTON_SIDE);
    let (cell, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let is_enabled = ui.is_enabled();
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, is_enabled, text));
    let is_near = response.hovered() || response.has_focus();
    let (fill, edge, ink) = match (is_main, is_near)
    {
        (true, false) => (colors.accent, Stroke::NONE, colors.on_accent),
        (true, true) => (theme::mixed(colors.accent, Color32::WHITE, 0.18), Stroke::NONE, colors.on_accent),
        (false, false) => (colors.raised, Stroke::new(1.0_f32, colors.line), colors.text),
        (false, true) => (colors.hovered, Stroke::new(1.0_f32, colors.faint), colors.text),
    };
    ui.painter().rect(cell, CornerRadius::same(theme::CONTROL_CORNER), fill, edge, egui::StrokeKind::Inside);
    let left = cell.left() + 11.0;
    icon.paint(ui.painter(), pos2(left + ICON_SIDE / 2.0, cell.center().y), ICON_SIDE * 0.9, ink);
    let text_at = pos2(left + ICON_SIDE + gap, cell.center().y - galley.size().y / 2.0);
    ui.painter().galley(text_at, galley, ink);
    return response;
}

#[cfg(test)]
mod tests
{
    use super::*;

    const ALL: [Icon; 71] = [
        Icon::Phone,
        Icon::Pause,
        Icon::Forward,
        Icon::Advice,
        Icon::Overview, Icon::Content, Icon::Sliders, Icon::Import, Icon::Play, Icon::Library, Icon::Telemetry, Icon::Health,
        Icon::Saves, Icon::Completion, Icon::Map, Icon::Game, Icon::Search, Icon::Close, Icon::ChevronLeft, Icon::ChevronRight, Icon::ChevronDown,
        Icon::ChevronUp, Icon::More, Icon::Plus, Icon::Minus, Icon::WholeMap, Icon::Globe, Icon::Block, Icon::Area, Icon::Sun, Icon::Moon, Icon::Reload, Icon::Pin,
        Icon::Route, Icon::Clock, Icon::Flag, Icon::Eye, Icon::EyeOff, Icon::Folder, Icon::Grip, Icon::Check, Icon::Locate, Icon::Person,
        Icon::Export, Icon::Sidebar, Icon::Remove, Icon::Edit, Icon::Warning, Icon::Copy, Icon::OpenAll,
        Icon::CloseAll, Icon::Order, Icon::Text, Icon::Link, Icon::Undo, Icon::Redo, Icon::Dumbbell,
        Icon::Award, Icon::Lock, Icon::LockOpen, Icon::Shield, Icon::Power, Icon::Star, Icon::StarFilled, Icon::Districts, Icon::SmallWindow, Icon::Above, Icon::Bytes, Icon::Memory, Icon::Keyboard, Icon::Help,
    ];

    #[test]
    fn every_icon_stays_on_its_square()
    {
        for icon in ALL
        {
            for part in icon.parts()
            {
                let reached: Vec<[f32; 2]> = match part
                {
                    Part::Path(points) | Part::Loop(points) | Part::Filled(points) | Part::Solid(points) => points.to_vec(),
                    Part::Ring(x, y, radius) | Part::Dot(x, y, radius) | Part::Arc { middle: [x, y], radius, .. } =>
                    {
                        vec![[x - radius, y - radius], [x + radius, y + radius]]
                    }
                };
                assert!(!reached.is_empty(), "{icon:?} has an empty part");
                assert!(reached.iter().flatten().all(|at| return (0.0..=GRID).contains(at)), "{icon:?}: {reached:?}");
            }
        }
    }

    #[test]
    fn a_whole_turn_comes_back_to_its_start()
    {
        let points = arc(pos2(5.0, 5.0), 2.0, 0.0, 1.0);
        let (first, last) = (points.first().expect("a start"), points.last().expect("an end"));
        assert!(first.distance(*last) < 0.001);
        assert!(points.iter().all(|point| return (point.distance(pos2(5.0, 5.0)) - 2.0).abs() < 0.001));
    }

    #[test]
    fn a_large_ring_is_as_round_as_a_small_one()
    {
        for (radius, share) in [(4.0, 1.0), (20.0, 0.5), (60.0, 0.98), (200.0, 0.98), (60.0, 0.02)]
        {
            let points = arc(pos2(0.0, 0.0), radius, 0.0, share);
            // The middle of each piece lies a little within the circle.
            let inmost = points.iter().zip(points.iter().skip(1)).map(|(one, other)| return radius - one.lerp(*other, 0.5).to_vec2().length()).fold(0.0, f32::max);
            assert!(inmost < 0.1, "{inmost} at a radius of {radius}");
        }
    }
}
