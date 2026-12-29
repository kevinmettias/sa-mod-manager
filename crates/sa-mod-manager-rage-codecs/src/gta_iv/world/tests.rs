use super::super::game_text::label_hash;
use super::*;
use crate::test_files::{MemoryFiles, TEST_KEY, TestTexture, dictionary, image_archive, packed_resource, virtual_pointer};

const LISTS: &str = "# the lists\r\nIMGLIST common:/data/images.txt\r\nWATER common:/DATA/WATER.DAT common:/DATA/WATERLOW.DAT\r\n\
    IDE platform:/DATA/MAPS/EAST/town.IDE\r\nIDE platform:/DATA/MAPS/gone.IDE\r\nIPL common:/DATA/MAP.ZON\r\nIPL platform:/DATA/MAPS/EAST/town.IPL\r\n";
const ARCHIVES: &str = "# in the order of the disk\r\nplatformimg:/data/maps/East/town\t1\r\nplatformimg:/data/maps/gone\t0\r\n";
const BALL: &str = "-1, -1, -1, 1, 1, 1, 0, 0, 0, 8";
const UPRIGHT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const MODEL_KIND: u32 = 110;

/// Parts of a file that are laid one after the other, and what leads to them.
#[derive(Default)]
struct Parts(Vec<u8>);

impl Parts
{
    fn lay(&mut self, bytes: &[u8]) -> usize
    {
        let at = self.0.len();
        self.0.extend_from_slice(bytes);
        self.0.resize(self.0.len().next_multiple_of(16), 0);
        return at;
    }

    fn set(&mut self, at: usize, bytes: &[u8])
    {
        self.0[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn lead(&mut self, at: usize, to: usize)
    {
        self.set(at, &virtual_pointer(to));
    }

    /// A list of things that lie elsewhere, and its length behind the number that leads to it.
    fn list(&mut self, at: usize, things: &[usize])
    {
        let numbers: Vec<u8> = things.iter().flat_map(|thing| return virtual_pointer(*thing)).collect();
        let list = self.lay(&numbers);
        self.lead(at, list);
        self.set(at + 4, &(things.len() as u16).to_le_bytes());
    }

    fn text(&mut self, text: &str) -> usize
    {
        return self.lay(format!("{text}\0").as_bytes());
    }

    /// A surface with its picture, drawn in the given round.
    fn surface(&mut self, round: u8, program: &str, picture: &str) -> usize
    {
        let surface = self.lay(&[0; 0x60]);
        let (texture, name) = (self.lay(&[0; 0x20]), self.text(picture));
        self.lead(texture + 0x14, name);
        // The first thing the program is given is no texture, the second is one of bumps.
        let given = self.lay(&[0; 12]);
        self.lead(given + 4, texture + 0x1000);
        self.lead(given + 8, texture);
        let kinds = self.lay(&[1, 0, 0]);
        let names: Vec<u8> = [1_u32, label_hash("BumpSampler"), label_hash("TextureSampler")].iter().flat_map(|name| return name.to_le_bytes()).collect();
        let (names, program) = (self.lay(&names), self.text(program));
        self.set(surface + 9, &[round]);
        self.set(surface + 0x1C, &3_u32.to_le_bytes());
        for (at, to) in [(0x14, given), (0x24, kinds), (0x34, names), (0x48, program)]
        {
            self.lead(surface + at, to);
        }
        return surface;
    }
}

/// A model at the end of `parts`: a square of `side` metres for each of its surfaces, and a
/// small triangle beside each.
fn model(parts: &mut Parts, second: &mut Vec<u8>, side: f32, surfaces: &[(u8, &str, &str)]) -> usize
{
    let model = parts.lay(&[0; 0x60]);
    let group = parts.lay(&[0; 0x20]);
    parts.lead(model + 8, group);
    let own: Vec<usize> = surfaces.iter().map(|(round, program, picture)| return parts.surface(*round, program, picture)).collect();
    parts.list(group + 8, &own);
    // Place, look, colour and the place on the texture.
    let form = parts.lay(&[0; 16]);
    for (at, number) in [(0, 0x59_u32), (4, 0x0400_0024), (8, 0x5599_6996), (12, 0x6755_5555)]
    {
        parts.set(form + at, &number.to_le_bytes());
    }
    let mut pieces = Vec::new();
    for _ in surfaces
    {
        let corners = [[0.0, 0.0], [side, 0.0], [side, side], [0.0, side], [0.1, 0.1]];
        let first = second.len();
        for [x, y] in corners
        {
            second.extend([x, y, 0.0, 0.0, 0.0, 1.0_f32].iter().flat_map(|number| return number.to_le_bytes()));
            second.extend([10, 20, 200, 128]);
            second.extend([x / side, y / side].iter().flat_map(|number| return number.to_le_bytes()));
        }
        let first_triangle = second.len();
        // The last one names a corner that is not there.
        second.extend([0_u16, 1, 2, 0, 2, 3, 0, 1, 4, 0, 1, 90].iter().flat_map(|corner| return corner.to_le_bytes()));
        second.resize(second.len().next_multiple_of(16), 0);
        let (piece, buffer, triangles) = (parts.lay(&[0; 0x50]), parts.lay(&[0; 0x20]), parts.lay(&[0; 0x20]));
        parts.lead(piece + 0x0C, buffer);
        parts.lead(piece + 0x1C, triangles);
        parts.set(piece + 0x2C, &12_u32.to_le_bytes());
        parts.set(buffer + 4, &5_u16.to_le_bytes());
        parts.set(buffer + 8, &(0x6000_0000 | first as u32).to_le_bytes());
        parts.lead(buffer + 0x10, form);
        parts.set(triangles + 8, &(0x6000_0000 | first_triangle as u32).to_le_bytes());
        pieces.push(piece);
    }
    let (versions, best) = (parts.lay(&[0; 16]), parts.lay(&[0; 0x20]));
    parts.lead(model + 0x40, versions);
    parts.list(versions, &[best]);
    parts.list(best + 4, &pieces);
    let of_pieces: Vec<u8> = (0..surfaces.len() as u16).flat_map(u16::to_le_bytes).collect();
    let of_pieces = parts.lay(&of_pieces);
    parts.lead(best + 0x10, of_pieces);
    return model;
}

fn model_file(side: f32, surfaces: &[(u8, &str, &str)]) -> Vec<u8>
{
    let (mut parts, mut second) = (Parts::default(), Vec::new());
    model(&mut parts, &mut second, side, surfaces);
    return packed_resource(MODEL_KIND, parts.0, second);
}

/// A file with two models, of which the second one has the name `name`.
fn models_file(name: &str) -> Vec<u8>
{
    let (mut parts, mut second) = (Parts::default(), Vec::new());
    let front = parts.lay(&[0; 0x20]);
    let first = model(&mut parts, &mut second, 5.0, &[(0, "gta_default.sps", "grass")]);
    let other = model(&mut parts, &mut second, 40.0, &[(0, "gta_default.sps", "roof")]);
    let names: Vec<u8> = [7, label_hash(name)].iter().flat_map(|name| return name.to_le_bytes()).collect();
    let names = parts.lay(&names);
    parts.lead(front + 0x10, names);
    parts.set(front + 0x14, &2_u16.to_le_bytes());
    parts.list(front + 0x18, &[first, other]);
    return packed_resource(MODEL_KIND, parts.0, second);
}

/// A list of what stands where: the name of each model, its place, its turn and the number
/// of its simple version.
fn placements(things: &[(&str, [f32; 3], [f32; 4], i32)]) -> Vec<u8>
{
    let mut bytes: Vec<u8> = [3_u32, things.len() as u32].iter().flat_map(|number| return number.to_le_bytes()).collect();
    bytes.resize(68, 0);
    for (name, place, turn, simple) in things
    {
        bytes.extend(place.iter().chain(turn).flat_map(|number| return number.to_le_bytes()));
        bytes.extend(label_hash(name).to_le_bytes());
        bytes.extend(0x180_u32.to_le_bytes());
        bytes.extend(simple.to_le_bytes());
        bytes.extend([0; 8]);
    }
    return bytes;
}

fn town() -> MemoryFiles
{
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let models = format!(
        "objs\r\nhouse, walls, 300, 0, 0, {BALL}, null\r\nLOD_house, lods, 700, 0, 0, {BALL}, town_lods\r\nslod_town, lods, 3000, 0, 0, {BALL}, town_lods\r\n\
         tree, walls, 200, 0, 0, {BALL}, null\r\nbin, walls, 40, 0, 0, {BALL}, null\r\ngone, walls, 300, 0, 0, {BALL}, null\r\nend\r\n\
         tobj\r\nlit_house, walls, 300, 0, 0, {BALL}, null, 33423487\r\nend\r\ntxdp\r\nwalls, bricks\r\nend\r\n"
    );
    let own = placements(&[("LOD_house", [10.0, 0.0, 0.0], UPRIGHT, 1), ("slod_town", [0.0; 3], UPRIGHT, -1), ("bin", [1.0; 3], UPRIGHT, -1)]);
    let streamed = placements(&[
        ("House", [10.0, 0.0, 0.0], [0.0, 0.0, half, half], 0),
        ("lit_house", [10.0, 0.0, 0.0], UPRIGHT, 0),
        ("tree", [30.0, 0.0, 0.0], UPRIGHT, -1),
        ("gone", [30.0, 0.0, 0.0], UPRIGHT, -1),
        ("never listed", [30.0, 0.0, 0.0], UPRIGHT, -1),
    ]);
    let elsewhere = placements(&[("tree", [99.0, 0.0, 0.0], UPRIGHT, -1)]);
    let house = model_file(20.0, &[(0, "gta_default.sps", "pack:/Bricks.dds"), (5, "gta_emissivenight_alpha.sps", "lit"), (3, "gta_cutout.sps", "ivy")]);
    let archive = image_archive(
        &[
            ("House.wdr", house),
            ("tree.wdr", model_file(4.0, &[(3, "gta_trees.sps", "leaves")])),
            ("bin.wdr", b"RSC no model".to_vec()),
            ("town_lods.wdd", models_file("lod_house")),
            ("walls.wtd", dictionary(&[TestTexture::solid("plaster", 4, [200, 190, 180])])),
            ("bricks.wtd", dictionary(&[TestTexture::solid("Bricks", 4, [150, 60, 40]), TestTexture::solid("large", 512, [1, 2, 3])])),
            ("lods.wtd", dictionary(&[TestTexture::solid("roof", 4, [90, 90, 90])])),
            ("town_stream0.wpl", streamed),
            ("town_party.wpl", elsewhere),
        ],
        true,
    );
    let corner = |x: f32, y: f32| return format!("{x} {y} 0.0 0 0 0 0 ");
    let sea = format!("{}{}{}{}5 1.0\r\n", corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0), corner(9.0, 9.0));
    return MemoryFiles::default()
        .with("common/data/gta.dat", LISTS.as_bytes().to_vec())
        .with("common/data/images.txt", ARCHIVES.as_bytes().to_vec())
        .with("common/data/water.dat", sea.into_bytes())
        .with("pc/data/maps/east/town.ide", models.into_bytes())
        .with("pc/data/maps/east/town.wpl", placements(&[]))
        .with("update/pc/data/maps/east/town.wpl", own)
        .with("pc/data/maps/east/town.img", archive);
}

fn key() -> Result<ArchiveCipher, CodecError>
{
    return Ok(ArchiveCipher::from_key(&TEST_KEY));
}

/// The place of the model of the first thing that stands there.
fn model_at(world: &World, things: &[Placed], x: f32) -> Model
{
    let thing = things.iter().find(|thing| return thing.place[0].to_bits() == x.to_bits()).expect("something stands there");
    return world.models[thing.model as usize].clone();
}

#[test]
fn the_files_are_the_ones_the_lists_name_and_a_mod_can_replace_them()
{
    let files = world_files(&town()).expect("the lists are there");
    assert_eq!(files.lists, ["pc/data/maps/east/town.ide", "update/pc/data/maps/east/town.wpl", "common/data/water.dat"]);
    assert_eq!(files.archives, ["pc/data/maps/east/town.img"]);
    assert!(world_files(&MemoryFiles::default()).expect_err("no lists").to_string().contains("gta.dat"));
}

#[test]
fn things_stand_by_day_and_from_afar_the_simple_version_stands_for_them()
{
    let world = world_with(&town(), &key).expect("a town");
    let places: Vec<f32> = world.placed.iter().map(|thing| return thing.place[0]).collect();
    assert_eq!(places, [1.0, 10.0, 30.0], "the bin, the house and the tree; what is lit at night, gone or never listed is not there");
    assert_eq!(world.near_only, 2, "a tree is seen from afar, a bin is not");
    assert_eq!(world.far.iter().map(|thing| return thing.place[0]).collect::<Vec<_>>(), [10.0], "the simplest one stands for a simple one only");
    let [x, y, _] = world.placed[1].turned([1.0, 0.0, 0.0]);
    assert_eq!((x.round() as i32, y.round() as i32), (0, -1), "a quarter to the right");
    assert_eq!(world.water.len(), 2);
    let house = model_at(&world, &world.placed, 10.0);
    assert_eq!((house.reach, house.textures.split(' ').count()), (8.0, 2), "its own textures and those they share");
}

#[test]
fn a_shape_has_the_surfaces_that_are_seen_by_day()
{
    let files = town();
    let world = world_with(&files, &key).expect("a town");
    let [house, simple, bin] = [model_at(&world, &world.placed, 10.0), model_at(&world, &world.far, 10.0), model_at(&world, &world.placed, 1.0)].map(|model| return model.shape);
    let shapes = city_shapes(&files, &[house.clone(), simple, bin], 0.0).expect("shapes");
    let surfaces: Vec<(&str, bool, usize)> = shapes[0].surfaces.iter().zip(0..).map(|(surface, number)| {
        let faces = shapes[0].faces.iter().filter(|face| return face.surface == number).count();
        return (surface.texture.as_str(), surface.is_solid, faces);
    }).collect();
    assert_eq!(surfaces, [("bricks", true, 3), ("ivy", false, 3)], "no light in the windows, and no triangle without its corners");
    assert_eq!((shapes[0].light[0], shapes[0].light[5]), ([200, 200, 200, 255], [200, 200, 200, 128]));
    assert_eq!(shapes[0].on_texture[2], [1.0, 1.0]);
    assert_eq!((shapes[1].surfaces[0].texture.as_str(), shapes[1].places[1]), ("roof", [40.0, 0.0, 0.0]), "the one with that name of two in the file");
    assert_eq!(shapes[2], Shape::default(), "what is no model has no shape");
    let coarse = city_shapes(&files, &[house], 25.0).expect("shapes");
    assert_eq!((coarse[0].faces.len(), coarse[0].places.len()), (4, 8), "the triangle that is smaller is left out");
    assert!(city_shapes(&files, &["nowhere".to_string()], 0.0).is_err());
}

#[test]
fn textures_come_from_their_own_file_first_and_no_larger_than_needed()
{
    let files = town();
    let world = world_with(&files, &key).expect("a town");
    let places: Vec<String> = model_at(&world, &world.placed, 10.0).textures.split(' ').map(str::to_string).collect();
    let textures = city_textures(&files, &places).expect("textures");
    let names: Vec<Vec<&str>> = textures.iter().map(|place| return place.iter().map(|texture| return texture.name.as_str()).collect()).collect();
    assert_eq!(names, [vec!["plaster"], vec!["bricks", "large"]]);
    assert_eq!(textures[0][0].sizes, [[180, 190, 200, 255].repeat(16)]);
    assert_eq!(textures[1][1].width, 512, "it has no smaller size");
}
