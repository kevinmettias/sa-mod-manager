//! Tests for which conflict strategies merge game-resource files by record.

use crate::game::ConflictStrategy;
use crate::game_strategies::has_game_resource_file_merge_with;

#[test]
fn only_the_modloader_strategy_merges_resource_files_in_its_sandbox()
{
    let modloader = ConflictStrategy::ModLoaderVirtual;
    let path = ConflictStrategy::Path;
    assert!(has_game_resource_file_merge_with(
        modloader,
        "modloader/ModA/data/handling.cfg"
    ));
    assert!(has_game_resource_file_merge_with(
        modloader,
        "modloader/ModA/data/maps/x.ide"
    ));
    assert!(
        !has_game_resource_file_merge_with(modloader, "data/handling.cfg"),
        "a copy outside the ModLoader sandbox is winner-take-all"
    );
    assert!(
        !has_game_resource_file_merge_with(modloader, "modloader/ModA/data/timecyc.dat"),
        "override-only data is never merged"
    );
    assert!(
        !has_game_resource_file_merge_with(path, "modloader/ModA/data/handling.cfg"),
        "a folder named modloader does not give a path-conflict game merge semantics"
    );
    assert!(!has_game_resource_file_merge_with(path, "common/data/vehicles.ide"));
    assert!(!has_game_resource_file_merge_with(
        modloader,
        "update/update.rpf/common/data/vehicles.ide"
    ));
    assert!(!has_game_resource_file_merge_with(path, "data/handling.cfg"));
}
