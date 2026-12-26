use super::IndexEntry;

#[test]
fn an_index_entry_is_found_by_its_full_name_in_any_case()
{
    let entry = IndexEntry {
        name: b"Ui_Map",
        extension: b"peg_pc",
        range: (1, 2),
    };
    assert_eq!(entry.full_name(), "Ui_Map.peg_pc");
    assert!(entry.is_named(b"ui_map.PEG_PC"));
    for other in ["ui_map", "ui_map.", "ui_mapx.peg_pc", "ui_map.peg_pcx", "ui_ma", "", "ui_map_peg_pc"]
    {
        assert!(!entry.is_named(other.as_bytes()), "{other}");
    }
    let bare = IndexEntry {
        name: b"readme",
        extension: b"",
        range: (0, 0),
    };
    assert_eq!(bare.full_name(), "readme");
    assert!(bare.is_named(b"README"));
    assert!(!bare.is_named(b"readme."));
    assert!(!bare.is_named(b"readme.txt"));
}
