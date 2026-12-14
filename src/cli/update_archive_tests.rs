//! Tests that an update archive is matched to its mod whatever the spelling of the mod id.

use crate::prelude::FixtureValue;

#[test]
fn an_update_archive_is_matched_to_its_mod_whatever_the_id_spelling()
{
    // Mod ids are normalised names (`skygfx`); `--archive SkyGFX=…` was
    // stored as typed, matched no item, and the update was reported as
    // skipped-unverified with the archive the user supplied unused.
    let archives = super::parse_archives(&["SkyGFX=C:/downloads/SkyGFX-4.2.zip".to_string()])
        .fixture("parse");
    assert_eq!(
        archives.get("skygfx"),
        Some(&std::path::PathBuf::from("C:/downloads/SkyGFX-4.2.zip"))
    );
}
