//! The places that no checklist has, read from an install where
//! `SA_MOD_MANAGER_REAL_GTA_SA_ROOT` names one. The install is only read.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use super::{MarkerPositions, ReadFile, marker_positions};
use crate::archive::MAIN_ARCHIVE;
use crate::positions::{ENTRANCE_CODEC, PICKUP_CODEC, SERVICE_CODEC, activity_positions, activity_sources, parked_vehicle_positions};

#[test]
fn a_real_install_gives_the_things_to_do_the_doors_and_the_pickups()
{
    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_SA_ROOT").map(PathBuf::from) else
    {
        eprintln!("real_data gta-sa places: skipped (SA_MOD_MANAGER_REAL_GTA_SA_ROOT is not set)");
        return;
    };
    let read: ReadFile<'_> = &|path| return std::fs::read(root.join(path)).ok();
    let read_archives = |archive: &str, offset: u64, length: usize| {
        let mut archive = File::open(root.join(archive)).ok()?;
        archive.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = vec![0; length];
        archive.read_exact(&mut bytes).ok()?;
        return Some(bytes);
    };
    for found in [
        activity_positions(read, &read_archives).expect("things to do"),
        marker_positions(ENTRANCE_CODEC, read).expect("doors"),
        marker_positions(PICKUP_CODEC, read).expect("pickups"),
        marker_positions(SERVICE_CODEC, read).expect("services"),
        parked_vehicle_positions(read, &|offset, length| return read_archives(MAIN_ARCHIVE, offset, length)).expect("parked vehicles"),
    ]
    {
        tell(&found);
    }
    assert!(!activity_sources(read, &read_archives).expect("sources").archived.is_empty());
}

fn tell(found: &MarkerPositions)
{
    let mut kinds: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (number, [x, y]) in found.positions.iter().enumerate()
    {
        let text = |texts: &[Option<String>]| return texts.get(number).cloned().flatten().unwrap_or_default();
        let kind = found.ids.get(number).map_or("", String::as_str);
        kinds.entry(kind).or_default().push(format!("{x:.0} {y:.0} [{}] {}", text(&found.names), text(&found.notes)));
    }
    for (kind, places) in kinds
    {
        eprintln!("{kind}: {}\n  {}", places.len(), places.join("\n  "));
    }
}
