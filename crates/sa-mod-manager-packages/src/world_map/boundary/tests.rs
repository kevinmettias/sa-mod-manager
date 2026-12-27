use super::super::NamedArea;
use super::super::areas::Districts;
use super::*;

fn area(name: &str, outline: &[Place]) -> NamedArea
{
    return NamedArea { name: name.to_string(), outline: outline.to_vec() };
}

fn boxed(name: &str, [left, low]: Place, [right, high]: Place) -> NamedArea
{
    return area(name, &[[left, low], [right, low], [right, high], [left, high]]);
}

fn surface(ground: &AreaGround) -> f64
{
    return ground.pieces.iter().map(|piece| return super::super::areas::double_surface(piece) / 2.0).sum();
}

/// How many corners each line has, and how large all it encloses is. A line
/// ends where it begins.
fn shape(ground: &AreaGround) -> (Vec<usize>, f64)
{
    for line in &ground.lines
    {
        assert_eq!(line.first(), line.last(), "{line:?}");
    }
    let mut corners: Vec<usize> = ground.lines.iter().map(|line| return line.len().saturating_sub(1)).collect();
    corners.sort_unstable();
    return (corners, surface(ground).round());
}

#[test]
fn boxes_of_one_name_are_one_area_without_lines_inside()
{
    let districts = Districts::new(vec![
        boxed("City", [0.0, 0.0], [100.0, 100.0]),
        boxed("Harbour", [10.0, 10.0], [30.0, 20.0]),
        boxed("Harbour", [20.0, 10.0], [50.0, 20.0]),
        boxed("Harbour", [10.0, 20.0], [20.0, 40.0]),
    ]);
    let harbour = districts.ground_of("Harbour").expect("it has ground");
    assert_eq!(shape(&harbour), (vec![6], 600.0), "an L of three boxes, two of them over each other");
    assert_eq!(shape(&districts.ground_of("City").expect("it has ground")), (vec![4], 10000.0), "a city holds its districts");
    assert_eq!(districts.ground_of("Nowhere"), None);
}

#[test]
fn a_smaller_district_is_cut_out_of_the_one_around_it()
{
    let districts = Districts::new(vec![
        boxed("City", [0.0, 0.0], [100.0, 100.0]),
        boxed("Centre", [10.0, 10.0], [60.0, 60.0]),
        boxed("Park", [20.0, 20.0], [30.0, 30.0]),
        boxed("Station", [50.0, 50.0], [70.0, 70.0]),
    ]);
    let centre = districts.ground_of("Centre").expect("it has ground");
    assert_eq!(shape(&centre), (vec![4, 6], 2500.0 - 100.0 - 100.0), "a hole and a bite, as Station is the smaller one");
    let station = districts.ground_of("Station").expect("it has ground");
    assert_eq!(shape(&station), (vec![4], 400.0));
}

#[test]
fn a_boundary_can_lie_at_any_angle()
{
    let districts = Districts::new(vec![
        area("Island", &[[0.0, 0.0], [40.0, 0.0], [20.0, 40.0]]),
        area("Island", &[[0.0, 20.0], [40.0, 20.0], [40.0, 30.0], [0.0, 30.0]]),
    ]);
    let island = districts.ground_of("Island").expect("it has ground");
    // The triangle of 800, and what the bar of 400 has beyond it.
    assert_eq!(shape(&island), (vec![11], 1050.0));
}

#[test]
fn a_part_that_only_touches_with_a_corner_is_a_part()
{
    let districts = Districts::new(vec![boxed("Isles", [0.0, 0.0], [10.0, 10.0]), boxed("Isles", [10.0, 10.0], [20.0, 20.0])]);
    let isles = districts.ground_of("Isles").expect("it has ground");
    assert!((surface(&isles) - 200.0).abs() < 0.001);
    assert_eq!(isles.lines.iter().map(|line| return line.len().saturating_sub(1)).sum::<usize>(), 8);
}
