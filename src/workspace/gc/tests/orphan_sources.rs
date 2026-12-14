//! Tests of source-swap and version-restore leftovers in a mod's library folder.

use super::*;

#[test]
fn a_replaced_source_is_kept_while_it_is_the_only_copy_of_the_mod()
{
    // A library swap renames the current source aside, then renames the
    // new one into place. Interrupted between the two, the mod has no
    // `source` and its files are only in `.replaced-source-*`; gc swept
    // that folder as swap debris once it was a day old, so the mod's only
    // library copy went to the trash and then expired.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-replaced-source-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let library = state_directory(&root).join("library");
    for (id, swap_finished) in a_replaced_source_is_kept_while_it_is_the_only_copy_of_the_mod_cases()
    {
        let replaced = library.join(id).join(format!(".replaced-source-{id}-1"));
        fs::create_dir_all(&replaced).fixture("create fixture");
        fs::write(replaced.join("mod.asi"), b"files").fixture("write fixture");
        backdate_file_time(&replaced);
        if swap_finished
        {
            fs::create_dir_all(library.join(id).join("source")).fixture("create fixture");
        }
    }

    let report = collect_gc(&root, DEFAULT_GC_KEEP).fixture("collect");

    assert!(
        report.orphan_sources.iter().any(|path| path.ends_with(".replaced-source-done-1")),
        "a finished swap's leftover is swept: {:?}",
        report.orphan_sources
    );
    assert!(
        !report.orphan_sources.iter().any(|path| path.ends_with(".replaced-source-crashed-1")),
        "the only copy of a mod is kept: {:?}",
        report.orphan_sources
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// Cases for `a_replaced_source_is_kept_while_it_is_the_only_copy_of_the_mod`, declared apart from the logic that reads them.
pub(super) fn a_replaced_source_is_kept_while_it_is_the_only_copy_of_the_mod_cases() -> Vec<(&'static str, bool)>
{
    return vec![("done", true), ("crashed", false)];
}

#[test]
fn an_interrupted_version_restore_leaves_no_copy_behind()
{
    // Restoring a captured version stages its files in
    // `.pending-version-*` beside the mod's source. gc swept the import's
    // `.pending-source-*` staging but not that one, so an interrupted
    // restore kept a whole copy of the mod in the library for good.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gc-pending-version-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let library = state_directory(&root).join("library").join("m");
    fs::create_dir_all(library.join("source")).fixture("create fixture");
    let staged = library.join(".pending-version-m-1");
    fs::create_dir_all(&staged).fixture("create fixture");
    fs::write(staged.join("mod.asi"), b"files").fixture("write fixture");
    backdate_file_time(&staged);

    let report = collect_gc(&root, DEFAULT_GC_KEEP).fixture("collect");

    assert!(
        report.orphan_sources.iter().any(|path| path.ends_with(".pending-version-m-1")),
        "the interrupted restore's staging is swept: {:?}",
        report.orphan_sources
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
