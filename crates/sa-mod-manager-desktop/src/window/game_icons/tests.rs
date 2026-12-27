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

/// Wait until the icons are there, as frames that follow each other do.
fn arrived(icons: &mut GameIcons, context: &egui::Context, named: &Arc<NamedIcons>)
{
    for _ in 0..600
    {
        icons.begin(context, named);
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
    let nothing = MapImage { width: 4, height: 4, rgba: vec![0; 64] };
    let named = Arc::new(BTreeMap::from([
        ("a_red_one".to_owned(), disc([220, 30, 30])),
        ("a_white_one".to_owned(), disc([255; 3])),
        ("nothing".to_owned(), nothing),
    ]));
    let mut icons = GameIcons::default();
    icons.begin(&context, &named);
    let place = |name: &str| return GameIcon::named(&context, name).map(|icon| return icon.place);
    assert!(place("a_red_one").is_none() || !icons.is_waiting(), "nothing is shown before it is there");
    arrived(&mut icons, &context, &named);
    let (red, white) = (place("a_red_one").expect("the red one"), place("a_white_one").expect("the white one"));
    assert!(red.bright != red.dull && red.bright != white.bright);
    assert!(place("nothing").is_none() && place("unheard_of").is_none());

    icons.begin(&context, &Arc::new(NamedIcons::new()));
    assert!(place("a_red_one").is_none() && !icons.is_waiting(), "another game does not have it");
}
