use super::*;

/// A program with these outlines somewhere in it, each corner as three numbers.
fn program(outlines: &[&[[f32; 2]]]) -> Vec<u8>
{
    let mut bytes = vec![0x90; 64];
    for outline in outlines
    {
        for [x, y] in *outline
        {
            bytes.extend([x.to_le_bytes(), y.to_le_bytes(), 0f32.to_le_bytes()].concat());
        }
        bytes.extend([0; 4]);
    }
    return bytes;
}

const SOUTH_WEST: [[f32; 2]; 6] =
    [[20.0, -3000.0], [-30.0, -1000.0], [-500.0, -400.0], [-1100.0, 400.0], [-3000.0, 1600.0], [-3000.0, -3000.0]];
const NORTH_EAST: [[f32; 2]; 6] =
    [[3000.0, 500.0], [900.0, 700.0], [-800.0, 700.0], [-2000.0, 2500.0], [-3000.0, 3000.0], [3000.0, 3000.0]];

/// A square of the whole map: its corners are those of the outlines, and no land lies between.
const WHOLE_MAP: [[f32; 2]; 4] = [[-3000.0, 3000.0], [-3000.0, -3000.0], [3000.0, -3000.0], [3000.0, 3000.0]];

const LEVEL: &[u8] = b"IPL DATA\\MAPS\\cull.IPL\r\n";
const ZONES: &[u8] = b"cull\r\n\
100.0, 200.0, -1.0, 0, 30.0, -1.0, 50.0, 0, 70.0, 4096, 0\r\n\
5.0, 5.0, 0.0, 0, 1.0, 0.0, 1.0, 0, 9.0, 8, 0\r\nend\r\n";

fn install(program: Vec<u8>, name: &'static str) -> impl Fn(&str) -> Option<Vec<u8>>
{
    return move |path| match path
    {
        "data/gta.dat" => Some(LEVEL.to_vec()),
        "DATA/MAPS/cull.IPL" => Some(ZONES.to_vec()),
        path if path == name => Some(program.clone()),
        _ => None,
    };
}

fn corners(outline: &[[f32; 2]]) -> Vec<[f64; 2]>
{
    return outline.iter().map(|[x, y]| return [f64::from(*x), f64::from(*y)]).collect();
}

#[test]
fn the_outlines_are_found_by_their_corner_and_not_by_a_place_in_the_program()
{
    let read = install(program(&[&WHOLE_MAP, &SOUTH_WEST, &NORTH_EAST]), "gta-sa.exe");
    let areas = closed_areas(&read).expect("the closed areas");
    let named: Vec<(&str, Vec<[f64; 2]>)> = areas.iter().map(|area| return (area.name.as_str(), area.outline.clone())).collect();
    assert_eq!(
        named,
        [
            ("San Fierro", corners(&SOUTH_WEST)),
            ("Las Venturas", corners(&NORTH_EAST)),
            ("Military zone", vec![[50.0, 170.0], [150.0, 170.0], [150.0, 230.0], [50.0, 230.0]]),
        ],
        "a zone without the flag is none"
    );
    for source in closed_area_sources(&read).expect("the sources")
    {
        assert!(read(&source).is_some(), "{source}");
    }
}

#[test]
fn a_program_without_the_outlines_is_a_reason()
{
    let refusal = |program: Vec<u8>, name| return closed_areas(&install(program, name)).expect_err("refused").to_string();
    assert!(refusal(program(&[&WHOLE_MAP]), "gta_sa.exe").contains("`gta_sa.exe` has no outline of the closed part `San Fierro`"));
    assert!(refusal(program(&[&SOUTH_WEST]), "gta_sa.exe").contains("`Las Venturas`"));
    assert!(refusal(Vec::new(), "other.exe").contains("has none of `gta_sa.exe`"));
}
