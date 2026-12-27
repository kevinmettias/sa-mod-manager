use super::*;
use crate::text_file::key_hash;

/// A text file with the texts of its first table and an empty second one.
fn text_file(texts: &[(&str, &str)]) -> Vec<u8>
{
    let size = |bytes: &[u8]| return u32::try_from(bytes.len()).expect("a small section").to_le_bytes();
    let mut data = Vec::new();
    let mut keys = Vec::new();
    for (key, text) in texts
    {
        keys.push([size(&data), key_hash(key).to_le_bytes()].concat());
        data.extend([text.as_bytes(), &[0]].concat());
    }
    let keys = keys.concat();
    let head = [4u16.to_le_bytes(), 8u16.to_le_bytes()].concat();
    let table = |name: &[u8; 8], offset: u32| return [name.as_slice(), &offset.to_le_bytes()].concat();
    let tables = [table(b"MAIN\0\0\0\0", 36), table(b"OTHER\0\0\0", 9999)].concat();
    return [
        head,
        [b"TABL".as_slice(), &size(&tables)].concat(),
        tables,
        [b"TKEY".as_slice(), &size(&keys)].concat(),
        keys,
        [b"TDAT".as_slice(), &size(&data)].concat(),
        data,
    ]
    .concat();
}

const ZONES: &[u8] = b"# comment\r\nzone\r\n\
HARB1, 0, 10.0, -20.5, -89.0, 30.0, 40.0, 110.0, 1, HARBOR\r\n\
LA, 0, -100.0, -200.0, -242.9, 300.0, 400.0, 900.0, 1, CITY\r\n\
NOTEXT, 0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1, NOTEXT\r\nend\r\n";

#[test]
fn districts_are_the_zones_with_the_names_the_game_shows()
{
    let text = text_file(&[("CITY", "Coast City"), ("harbor", "Harbour")]);
    let read = |path: &str| match path
    {
        "data/info.zon" => Some(ZONES.to_vec()),
        "text/american.gxt" => Some(text.clone()),
        _ => None,
    };
    let areas = map_areas(&read).expect("districts");
    assert_eq!(
        areas,
        [
            MapArea {
                name: "Harbour".to_string(),
                region: Some("Coast City".to_string()),
                outline: vec![[10.0, -20.5], [30.0, -20.5], [30.0, 40.0], [10.0, 40.0]],
            },
            MapArea {
                name: "Coast City".to_string(),
                region: None,
                outline: vec![[-100.0, -200.0], [300.0, -200.0], [300.0, 400.0], [-100.0, 400.0]],
            },
        ],
        "a zone without a text has no name to show"
    );
    for source in area_sources()
    {
        assert!(read(&source).is_some(), "{source}");
    }
}

#[test]
fn a_territory_has_the_name_of_its_zone_in_the_checklist()
{
    let read = |path: &str| return (path == ZONE_FILE).then(|| return ZONES.to_vec());
    let areas = territory_areas(&read).expect("zones");
    let names: Vec<&str> = areas.iter().map(|area| return area.name.as_str()).collect();
    assert_eq!(names, ["harb1", "la", "notext"], "the text file is not needed");
    assert_eq!(areas.first().map(|area| return area.outline.len()), Some(4));
    assert_eq!(territory_sources(), [ZONE_FILE]);
}

#[test]
fn a_missing_or_foreign_file_is_a_reason()
{
    let refusal = |zones: Option<&[u8]>, text: Option<Vec<u8>>| {
        let read = |path: &str| {
            return if path == ZONE_FILE { zones.map(<[u8]>::to_vec) } else { text.clone() };
        };
        return map_areas(&read).expect_err("refused").to_string();
    };
    assert!(refusal(None, Some(text_file(&[]))).contains("`data/info.zon`"));
    assert!(refusal(Some(ZONES), None).contains("no readable `text/american.gxt`"));
    let foreign = refusal(Some(ZONES), Some(b"TABL of another game".to_vec()));
    assert!(foreign.contains("not a San Andreas text file"), "{foreign}");
    let mut short = text_file(&[("CITY", "Coast City")]);
    short.truncate(60);
    let short = refusal(Some(ZONES), Some(short));
    assert!(short.contains("not a San Andreas text file"), "{short}");
    let unnamed = refusal(Some(ZONES), Some(text_file(&[("OTHER", "Elsewhere")])));
    assert!(unnamed.contains("names no zone"), "{unnamed}");
}

/// The key of a text is a plain hash, so a public name checks it.
#[test]
fn a_text_key_is_hashed_as_the_game_does()
{
    assert_eq!(key_hash("123456789"), !0xCBF4_3926, "the CRC-32 check value, not inverted");
    assert_eq!(key_hash("harbor"), key_hash("HARBOR"));
}
