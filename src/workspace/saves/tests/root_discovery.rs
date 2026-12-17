//! Tests of save folder discovery: deduplicated candidates, the EFLC preference and the Documents folder Windows reports.

#[cfg(windows)]
use super::super::document_homes::known_documents_folder;
use super::super::root_discovery::{EflcPreference, ordered_save_candidates, save_root_candidates_from, variant_save_candidates_from};
use super::*;

#[test]
fn save_candidates_are_deduplicated()
{
    let candidates = ordered_save_candidates(Some(GameAdapterId::GtaV), EflcPreference::Ignore);
    if candidates.is_empty()
    {
        return;
    }
    let mut unique: Vec<String> = candidates
        .iter()
        .map(|path| {
            path.to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase()
        })
        .collect();
    let total = unique.len();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), total, "duplicate candidate paths");
}

#[test]
fn eflc_variant_prefers_the_eflc_save_folder()
{
    let candidates = ordered_save_candidates(Some(GameAdapterId::GtaIv), EflcPreference::Prefer);
    if candidates.is_empty()
    {
        // No USERPROFILE on this platform; nothing to order.
        return;
    }
    assert!(candidates
        .first()
        .expect("a preferred save candidate")
        .to_string_lossy()
        .to_ascii_lowercase()
        .ends_with("eflc"));
    let default = ordered_save_candidates(Some(GameAdapterId::GtaIv), EflcPreference::Ignore);
    assert!(default
        .first()
        .expect("a default save candidate")
        .to_string_lossy()
        .to_ascii_lowercase()
        .contains("gta iv"));
}

#[test]
fn a_documents_folder_moved_off_the_profile_is_searched_for_saves()
{
    // Windows lets the owner move Documents anywhere (its Location tab,
    // folder redirection), and the game keeps its saves under the folder
    // Windows reports. Only the profile's own Documents and OneDrive's
    // were searched, so a moved Documents' saves were never found: no
    // snapshot was taken before a run, and a managed session could not
    // start.
    let moved = PathBuf::from("D:\\Moved\\Documents");
    let profile = PathBuf::from("C:\\Users\\owner");
    let homes = DocumentHomes {
        known: Some(moved.clone()),
        user_profile: Some(profile.clone()),
        onedrive: Vec::new(),
    };

    let candidates = save_root_candidates_from(Some(GameAdapterId::GtaSa), &homes);

    let moved_saves = moved.join("GTA San Andreas User Files");
    let profile_saves = profile.join("Documents").join("GTA San Andreas User Files");
    let position = |wanted: &Path| candidates.iter().position(|path| path == wanted);
    assert!(position(&moved_saves).is_some(), "{candidates:?}");
    assert!(
        position(&moved_saves) < position(&profile_saves),
        "the folder Windows reports comes first: {candidates:?}"
    );
}

#[cfg(windows)]
#[test]
fn windows_reports_the_users_documents_folder()
{
    let known = known_documents_folder();
    assert!(known.as_ref().is_some_and(|path| path.is_absolute()), "{known:?}");
    assert!(DocumentHomes::current().documents().first() == known.as_ref());
}

#[test]
fn gta_v_enhanced_reads_its_own_save_folder_and_the_legacy_edition_never_does()
{
    // GTA V Enhanced keeps its profiles in `Rockstar Games\GTAV Enhanced`.
    // The only folder known was the legacy edition's `GTA V`, so an Enhanced
    // install read, snapshotted and vaulted the legacy edition's saves.
    let homes = DocumentHomes {
        known: Some(PathBuf::from(r"C:\Docs")),
        user_profile: None,
        onedrive: Vec::new(),
    };
    let enhanced = variant_save_candidates_from(Some(GameAdapterId::GtaV), Some("gtav-enhanced"), &homes);
    assert_eq!(enhanced, vec![PathBuf::from(r"C:\Docs").join("Rockstar Games").join("GTAV Enhanced")]);
    assert!(variant_save_candidates_from(Some(GameAdapterId::GtaV), Some("gtav-legacy"), &homes).is_empty());
    assert!(variant_save_candidates_from(Some(GameAdapterId::GtaV), None, &homes).is_empty());
    let shared = save_root_candidates_from(Some(GameAdapterId::GtaV), &homes);
    assert!(
        shared.iter().all(|path| !path.to_string_lossy().contains("GTAV Enhanced")),
        "the legacy edition never reads Enhanced's folder: {shared:?}"
    );
}
