//! Tests for which adapters merge game-resource files by record.

use crate::game::GameAdapterId;

#[test]
fn only_the_modloader_adapter_merges_resource_files_in_its_sandbox()
{
    assert!(
        GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/handling.cfg")
    );
    assert!(GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/maps/x.ide"));
    assert!(
        !GameAdapterId::GtaSa.has_game_resource_file_merge("data/handling.cfg"),
        "a copy outside the ModLoader sandbox is winner-take-all"
    );
    assert!(
        !GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/timecyc.dat"),
        "override-only data is never merged"
    );
    assert!(
        !GameAdapterId::GtaIv.has_game_resource_file_merge("modloader/ModA/data/handling.cfg"),
        "a folder named modloader does not give another game merge semantics"
    );
    assert!(!GameAdapterId::GtaIv.has_game_resource_file_merge("common/data/vehicles.ide"));
    assert!(
        !GameAdapterId::GtaV
            .has_game_resource_file_merge("update/update.rpf/common/data/vehicles.ide")
    );
    assert!(!GameAdapterId::SaintsRow2.has_game_resource_file_merge("data/handling.cfg"));
}
