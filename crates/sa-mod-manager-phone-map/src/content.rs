//! What a phone can be shown. All of it goes over the home network as it stands here, so it
//! has nothing that says whose PC it is: no path, no name of a save, no name of a person.

use serde::Serialize;

/// A picture file, as it is sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture
{
    pub bytes: Vec<u8>,
    pub format: PictureFormat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureFormat
{
    Png,
    Jpeg,
}

impl PictureFormat
{
    pub(crate) fn mime(self) -> &'static str
    {
        return match self
        {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        };
    }
}

/// Everything that is on the map, in one state of the save.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Places
{
    /// The name of the game.
    pub title: String,
    pub kinds: Vec<Kind>,
    pub marks: Vec<Mark>,
    /// The numbers of the world count metres.
    pub is_in_metres: bool,
}

/// One kind of things, with its sign.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Kind
{
    pub name: String,
    /// As a style sheet writes it.
    pub color: String,
    /// The game's own icon, by its number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<usize>,
    pub sign: Sign,
    /// It is on the map of the PC now.
    pub is_shown: bool,
    pub done: usize,
    pub all: usize,
}

/// What tells a kind from the others where the game has no icon for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Sign
{
    /// One character.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub letter: String,
    /// A shape on a square of 24 units, as SVG writes a path, for a kind without a letter.
    /// One within another is a hole in it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub shape: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State
{
    #[default]
    Open,
    /// It is missing and cannot be done yet.
    Later,
    Done,
}

/// One thing on the map.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Mark
{
    /// Its kind, by its place in [`Places::kinds`].
    pub kind: usize,
    /// The game's own icon, where it is not that of the kind.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<usize>,
    pub name: String,
    /// The part of the city it is in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// What helps to find it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Where it is on the picture, 0 to 1 on both axes.
    pub at: [f32; 2],
    /// Where it is in the world, for how far away it is.
    pub world: [f64; 2],
    pub state: State,
    /// The game has counted it, and no save has it yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_unsaved: bool,
}

/// The way to the next stop of a planned route.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Way
{
    /// What is there.
    pub name: String,
    /// Where the way ends, on the picture and in the world.
    pub at: [f32; 2],
    pub world: [f64; 2],
    /// The kind of what is there.
    pub kind: Option<usize>,
    /// How far it is on the way, in words.
    pub distance: Option<String>,
    /// The line on the picture.
    pub line: Vec<[f32; 2]>,
    /// How many stops are left, this one among them.
    pub stops: usize,
}

/// Where the player is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Player
{
    pub at: [f32; 2],
    pub world: [f64; 2],
    /// Where they look, in degrees clockwise from the top of the picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turned: Option<f32>,
    /// In a house, whose door is marked.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_inside: bool,
    /// The running game says so, and not the last save.
    pub is_live: bool,
}

/// What is asked for several times a second.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Now
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<Player>,
    /// How many things the game has counted that are in no save yet.
    pub unsaved: usize,
}
