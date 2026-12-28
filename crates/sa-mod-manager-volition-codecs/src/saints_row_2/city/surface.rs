//! What a triangle of the city is on a map: a road, a roof, grass. The game's files
//! have no such word, but the names of the textures and of the objects say it.

/// The colours follow the game's own map of the city, which is drawn in few of them:
/// black streets, grey highways, a yellow railway, pale pavements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface
{
    Street,
    Highway,
    /// A parking lot or a yard.
    Lot,
    /// The lines on one.
    Line,
    Runway,
    Pavement,
    Concrete,
    Grass,
    Dirt,
    Sand,
    Rock,
    Planks,
    /// What carries the railway over the streets, and its rails.
    Viaduct,
    Rails,
    Glass,
    Water,
    /// A roof, a wall or anything else that is built.
    Building,
}

/// Textures that lie on something else and only make it look used, or that are not
/// seen from afar.
const UNSEEN_TEXTURES: &[&str] = &[
    "shadow", "wave", "lighting", "wire", "cloud", "glow", "godray", "beam", "fog", "stain", "grime", "litter", "trash", "skid", "pothole",
    "decal", "patch", "burnt", "missing", "black.tga", "weed", "bush", "leaf", "leaves", "ivy", "flower", "grassplane", "grasstall",
    "mulchring", "chainlink", "barbwire", "sewer", "mnhole", "brickhole", "dirtst", "poster", "graffiti", "tag_", "plot_lines",
];

/// The same for whole objects: shadows, dirt, tar strips and what breaks the waves.
const UNSEEN_OBJECTS: &[&str] = &["sdw", "_shd", "wavekiller", "grime", "decal", "tarstrip", "roaddirt", "spill", "litter", "trash", "crack", "puddle"];

/// The words in the name of a texture, the first that fits.
const TEXTURES: &[(&[&str], Surface)] = &[
    (&["prkline", "parkline", "xwalk", "grasslines"], Surface::Line),
    (&["sr2pavement", "streetbase"], Surface::Street),
    (&["runway"], Surface::Runway),
    (&["blacktop", "asphalt"], Surface::Lot),
    (&["sidewlk", "sidewalk", "sdwalk", "sdwlk", "curb", "cobble", "flagstn", "brix", "tile1_co", "stone_plate"], Surface::Pavement),
    (&["grass"], Surface::Grass),
    (&["dirt", "gravel", "woodchip", "mulch", "coal"], Surface::Dirt),
    (&["sand"], Surface::Sand),
    (&["cliff", "shorestone", "stonestrata", "port_stone"], Surface::Rock),
    (&["dock_wood", "ma_bwlk", "plank"], Surface::Planks),
    (&["eltrack"], Surface::Rails),
    (&["ter_conc", "conc_ribbed"], Surface::Concrete),
    (&["glass", "_gl."], Surface::Glass),
];

impl Surface
{
    /// What a texture stands for; none for one that is not drawn.
    pub(super) fn of_texture(name: &str) -> Option<Self>
    {
        let name = name.to_ascii_lowercase();
        let has = |words: &[&str]| return words.iter().any(|word| return name.contains(word));
        if has(&["water_wave", "ds_water"])
        {
            return Some(Self::Water);
        }
        if has(UNSEEN_TEXTURES)
        {
            return None;
        }
        let found = TEXTURES.iter().find(|(words, _)| return has(words));
        return Some(found.map_or(Self::Building, |(_, surface)| return *surface));
    }

    /// What it is on an object: the same asphalt covers highways, runways and lots.
    pub(super) fn on(self, object: &ObjectKind) -> Self
    {
        return match (object, self)
        {
            (ObjectKind::Highway, Self::Lot | Self::Street) => Self::Highway,
            (ObjectKind::Runway, Self::Lot | Self::Street) => Self::Runway,
            (ObjectKind::Street, Self::Lot) => Self::Street,
            (ObjectKind::Railway, Self::Building | Self::Concrete | Self::Planks) => Self::Viaduct,
            _ => self,
        };
    }

    pub(super) fn color(self) -> [f32; 3]
    {
        return match self
        {
            Self::Street => [16.0, 16.0, 18.0],
            Self::Highway => [66.0, 65.0, 66.0],
            Self::Lot => [27.0, 27.0, 29.0],
            Self::Line => [120.0, 118.0, 112.0],
            Self::Runway => [84.0, 81.0, 80.0],
            Self::Pavement => [134.0, 128.0, 116.0],
            Self::Concrete => [142.0, 135.0, 124.0],
            Self::Grass => [70.0, 83.0, 54.0],
            Self::Dirt => [92.0, 78.0, 60.0],
            Self::Sand => [168.0, 161.0, 142.0],
            Self::Rock => [84.0, 78.0, 70.0],
            Self::Planks => [104.0, 92.0, 76.0],
            Self::Viaduct => [126.0, 107.0, 36.0],
            Self::Rails => [188.0, 160.0, 50.0],
            Self::Glass => [112.0, 122.0, 126.0],
            Self::Water => [52.0, 82.0, 100.0],
            Self::Building => [138.0, 130.0, 119.0],
        };
    }

    /// How much darker or lighter it gets with its slope, as a share of its colour. A
    /// roof shows its shape by that, and a street is a street uphill as well.
    pub(super) fn relief(self) -> f32
    {
        return match self
        {
            Self::Building | Self::Glass => 0.9,
            Self::Rock => 0.8,
            Self::Grass | Self::Dirt | Self::Sand => 0.6,
            _ => 0.25,
        };
    }

    /// Whether it looks as its place does on the game's own map: a red roof is red.
    pub(super) fn takes_own_color(self) -> bool
    {
        return matches!(self, Self::Building | Self::Glass | Self::Concrete | Self::Planks | Self::Rock);
    }

    /// Whether it is open ground, whose colour changes from one part of the city to the
    /// next and not from one object to the next.
    pub(super) fn is_ground(self) -> bool
    {
        return matches!(self, Self::Grass | Self::Dirt);
    }
}

/// What an object is, as far as it changes how its textures are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ObjectKind
{
    Highway,
    Street,
    Runway,
    Railway,
    Other,
}

impl ObjectKind
{
    /// The kind by its name; none for an object that is not drawn.
    pub(super) fn of(name: &str) -> Option<Self>
    {
        let name = name.to_ascii_lowercase();
        if name.starts_with("shd") || UNSEEN_OBJECTS.iter().any(|word| return name.contains(word))
        {
            return None;
        }
        let kind = match name
        {
            _ if name.starts_with("hwy") => Self::Highway,
            _ if name.contains("runway") => Self::Runway,
            _ if name.starts_with("el_") => Self::Railway,
            _ if name.starts_with("sr_road") || name.starts_with("ma_road") => Self::Street,
            _ => Self::Other,
        };
        return Some(kind);
    }
}
