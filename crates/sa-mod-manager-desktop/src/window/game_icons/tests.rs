//! All icons in here are made up.

use super::*;
use super::fitted::fitted;
use super::redrawn::redrawn;
use eframe::egui::ColorImage;

/// An icon of 16 pixels a side: a disc of this colour with a black rim, on nothing.
fn disc(color: [u8; 3]) -> MapImage
{
    let mut rgba = Vec::new();
    for row in 0..16_u8
    {
        for column in 0..16_u8
        {
            let away = (f32::from(column) - 7.5).hypot(f32::from(row) - 7.5);
            let [red, green, blue] = if away < 5.0 { color } else { [0; 3] };
            rgba.extend([red, green, blue, if away < 7.0 { 255 } else { 0 }]);
        }
    }
    return MapImage { width: 16, height: 16, rgba };
}

fn at(image: &ColorImage, column: usize, row: usize) -> [u8; 4]
{
    return image.pixels.get(row.saturating_mul(image.width()).saturating_add(column)).copied().expect("a pixel").to_array();
}

fn cell_of(icon: &MapImage) -> fitted::FittedIcon
{
    return fitted(&redrawn(icon).expect("an icon"));
}

#[test]
fn a_tiny_icon_is_redrawn_round_and_with_steep_edges()
{
    let cell = cell_of(&disc([220, 30, 30])).bright;
    assert_eq!(cell.size, [CELL, CELL]);
    let [red, green, blue, cover] = at(&cell, 64, 64);
    assert!(red > 200 && green < 50 && blue < 50 && cover == 255, "the middle keeps its colour: {red} {green} {blue} {cover}");
    // From the middle along a slanted line the colour ends at once, though eight
    // pixels of the cell were one of the icon.
    let along: Vec<u8> = (0..45).map(|step| return at(&cell, 64 + step, 64 + step)[0]).collect();
    let between = along.iter().filter(|red| return (50..190).contains(*red)).count();
    assert!(between <= 4, "{between} pixels between the colour and its rim: {along:?}");
}

#[test]
fn every_icon_fills_its_cell_and_leaves_the_border_free()
{
    // The same disc with a lot of nothing around it.
    let small = disc([30, 200, 60]);
    let nothing = |pixels: usize| return vec![0_u8; pixels * 4];
    let mut rgba = nothing(48 * 3);
    for line in small.rgba.chunks_exact(16 * 4)
    {
        rgba.extend([nothing(25), line.to_vec(), nothing(7)].concat());
    }
    rgba.extend(nothing(48 * 21));
    let roomy = MapImage { width: 48, height: 40, rgba };
    let (close, roomy) = (cell_of(&small).bright, cell_of(&roomy).bright);
    assert_eq!(close, roomy, "how much nothing the game leaves around an icon does not matter");
    for along in 0..CELL
    {
        for [column, row] in [[along, 0], [along, CELL - 1], [0, along], [CELL - 1, along]]
        {
            assert_eq!(at(&close, column, row)[3], 0, "the border at {column}, {row} belongs to nobody");
        }
    }
    assert!(at(&close, 12, 64)[3] > 200, "the icon reaches as far as it may");
}

/// What is right beside a square of this grey: how light it is, and how much of the
/// ground it covers.
fn beside_a_square_of(grey: u8) -> [u8; 2]
{
    let square = MapImage { width: 8, height: 8, rgba: [grey, grey, grey, 255].repeat(64) };
    let [red, _, _, cover] = at(&cell_of(&square).bright, (CELL - INNER) / 2 - 2, 64);
    return [red, cover];
}

#[test]
fn a_rim_sets_an_icon_off_from_any_ground()
{
    let [light, cover] = beside_a_square_of(255);
    assert!(light < 90 && cover > 120, "a white icon has a dark rim: {light} {cover}");
    let [light, cover] = beside_a_square_of(0);
    assert!(light > 100 && cover > 120, "a black one has a light rim: {light} {cover}");
}

#[test]
fn an_icon_with_a_black_rim_gets_no_second_one()
{
    let cell = cell_of(&disc([220, 30, 30])).bright;
    let covers = [at(&cell, (CELL - INNER) / 2 - 3, 64)[3], at(&cell, (CELL - INNER) / 2 + 3, 64)[3]];
    assert!(covers[0] < 12 && covers[1] > 200, "it ends where the game ends it: {covers:?}");
}

#[test]
fn a_soft_shadow_is_no_black_rim()
{
    let mut icon = disc([255; 3]);
    for pixel in icon.rgba.chunks_exact_mut(4).filter(|pixel| return pixel.starts_with(&[0, 0, 0, 255]))
    {
        pixel.copy_from_slice(&[0, 0, 0, 90]);
    }
    // The disc begins at 25: this is on its shadow, just beside it.
    let cover = at(&cell_of(&icon).bright, 21, 64)[3];
    assert!(cover > 170, "a letter with a faint shadow is lost on bright ground: {cover}");
}

/// A white square of 60 pixels a side with a black outline this wide.
fn outlined(outline: u8) -> MapImage
{
    let is_inside = |at: u8| return (outline..60_u8.saturating_sub(outline)).contains(&at);
    let pixels = (0..60_u8).flat_map(|row| return (0..60_u8).map(move |column| return (row, column)));
    let rgba = pixels.flat_map(|(row, column)| {
        let grey = if is_inside(row) && is_inside(column) { 255 } else { 0 };
        return [grey, grey, grey, 255];
    });
    return MapImage { width: 60, height: 60, rgba: rgba.collect() };
}

#[test]
fn a_black_rim_too_thin_for_a_small_marker_is_widened()
{
    // How far the black goes out of the square in the middle row.
    let around = |outline: u8| {
        let cell = cell_of(&outlined(outline)).bright;
        return (0..64).filter(|column| return at(&cell, *column, 64)[3] > 100).count();
    };
    let (thin, wide) = (around(2), around(6));
    assert!(thin >= wide + 4, "a thin outline gets a rim ({thin}), a wide one does not ({wide})");
}

#[test]
fn a_dull_icon_is_darker_and_nearly_grey()
{
    let icon = cell_of(&disc([240, 60, 40]));
    let ([red, green, ..], [dull_red, dull_green, ..]) = (at(&icon.bright, 64, 64), at(&icon.dull, 64, 64));
    assert!(dull_red < red && dull_red.abs_diff(dull_green) < red.abs_diff(green) / 4);
}

#[test]
fn a_picture_of_nothing_is_no_icon()
{
    assert!(redrawn(&MapImage { width: 16, height: 16, rgba: vec![0; 16 * 16 * 4] }).is_none());
    assert!(redrawn(&MapImage { width: 16, height: 16, rgba: vec![255; 12] }).is_none(), "fewer pixels than it says");
    assert!(redrawn(&MapImage { width: 0, height: 0, rgba: Vec::new() }).is_none());
}

#[test]
fn a_small_marker_is_painted_from_a_small_sheet()
{
    assert_eq!([20.0, 32.0, 33.0, 64.0, 100.0, 128.0, 400.0].map(sheet_for), [2, 2, 1, 1, 0, 0, 0]);
}

/// What a package names, which has nothing but its name here.
fn source_of(package_id: &str) -> Arc<IconSource>
{
    let spec = IconsSpec {
        codec: "made-up".to_owned(),
        player: None,
        categories: BTreeMap::from([("shops".to_owned(), "a_shop".to_owned())]),
        people: BTreeMap::from([("Ann".to_owned(), "a_red_one".to_owned())]),
        items: Vec::new(),
        drawings: BTreeMap::new(),
    };
    return IconSource::of(package_id, Path::new("made-up"), Some(&spec)).expect("a package with icons");
}

/// The icons of the made-up packages: one has a red and a white one, one a white
/// one, and the files of the last cannot be read.
fn read_made_up(source: &IconSource) -> Result<NamedIcons, String>
{
    let white = ("a_white_one".to_owned(), disc([255; 3]));
    return match source.package_id.as_str()
    {
        "both" => Ok(BTreeMap::from([
            ("a_red_one".to_owned(), disc([220, 30, 30])),
            white,
            ("nothing".to_owned(), MapImage { width: 4, height: 4, rgba: vec![0; 64] }),
        ])),
        "white" => Ok(BTreeMap::from([white])),
        _ => Err("no such file".to_owned()),
    };
}

/// Wait until the icons are there, as frames that follow each other do.
fn arrived(icons: &mut GameIcons, context: &egui::Context, game: &str, source: &Arc<IconSource>)
{
    for _ in 0..600
    {
        icons.follow_with(read_made_up, context, Path::new(game), Some(source));
        if !icons.is_waiting()
        {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("the icons did not arrive");
}

#[test]
fn icons_arrive_by_name_and_go_with_their_game()
{
    let context = egui::Context::default();
    let both = source_of("both");
    let mut icons = GameIcons::default();
    icons.follow_with(read_made_up, &context, Path::new("one"), Some(&both));
    let place = |name: &str| return GameIcon::named(&context, name).map(|icon| return icon.place);
    assert!(place("a_red_one").is_none() || !icons.is_waiting(), "nothing is shown before it is there");
    arrived(&mut icons, &context, "one", &both);
    let (red, white) = (place("a_red_one").expect("the red one"), place("a_white_one").expect("the white one"));
    assert!(red.bright != red.dull && red.bright != white.bright);
    assert!(place("nothing").is_none() && place("unheard_of").is_none());

    // The next save of the game names the same ones, and nothing is known while it is read.
    icons.follow_with(read_made_up, &context, Path::new("one"), None);
    icons.follow_with(read_made_up, &context, Path::new("one"), Some(&source_of("both")));
    assert!(place("a_red_one").is_some() && !icons.is_waiting(), "the icons are not read twice");

    icons.follow_with(read_made_up, &context, Path::new("two"), None);
    assert!(place("a_white_one").is_none() && !icons.is_waiting(), "another game does not have it");
    arrived(&mut icons, &context, "two", &source_of("white"));
    assert!(place("a_white_one").is_some() && place("a_red_one").is_none());
}

#[test]
fn symbols_stand_in_for_icons_that_are_put_away_or_cannot_be_read()
{
    let context = egui::Context::default();
    let mut icons = GameIcons::default();
    arrived(&mut icons, &context, "one", &source_of("both"));
    icons.put_away(&context);
    assert!(GameIcon::named(&context, "a_red_one").is_none());
    arrived(&mut icons, &context, "one", &source_of("both"));
    assert!(GameIcon::named(&context, "a_red_one").is_some(), "they come back when they are wanted again");
    arrived(&mut icons, &context, "two", &source_of("unreadable"));
    assert!(GameIcon::named(&context, "a_red_one").is_none());
}

#[test]
fn an_item_has_the_icon_of_the_one_who_gives_it_before_that_of_its_category()
{
    let source = source_of("both");
    assert_eq!(source.of_category("shops"), Some("a_shop"));
    assert_eq!(source.of_item("shops", "one", Some("Ann")), Some("a_red_one"));
    assert_eq!(source.of_item("shops", "one", Some("Bob")), Some("a_shop"));
    assert_eq!(source.of_item("races", "one", None), None);
}
