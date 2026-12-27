//! Comparing an environment with its manifest, and which unexpected or rewritten files count.

use crate::model::CowEntryKind;
use super::{Serialize, log_warn, Path, CowEntry, fs, modified_unix, sha256_file, AppError, HashDepth, environment_root, read_manifest, entry_key, link_count, collect_files_recursive, relative_string};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CowVerifyReport
{
    pub(crate) profile: String,
    pub(crate) environment_root: String,
    pub(crate) ok: bool,
    /// The manifest's recipe digest, so a caller can compare this environment
    /// with another build or a recorded expectation.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) recipe_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
    pub(crate) missing: Vec<String>,
    pub(crate) changed: Vec<String>,
    /// Files present under the environment root that the manifest does not
    /// know about (for example an injected DLL). Reported, not a failure: games
    /// legitimately create files in their environment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) unexpected: Vec<String>,
    /// Unexpected executable/runtime content (DLL/ASI/EXE/script). These block
    /// verification; logs and caches do not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) unsafe_unexpected: Vec<String>,
    pub(crate) notes: Vec<String>,
}

/// Launch-time entry check: size and mtime are the cheap path; when the mtime
/// moved but a recorded hash still matches, the file is unchanged.
///
/// The manager rewrites some environment files itself (for example when it
/// re-activates ModLoader), which updates mtimes without changing bytes. A full
/// hash pass on every launch is too slow for a multi-gigabyte environment, so a
/// metadata mismatch falls back to the recorded hash instead of refusing the
/// launch. An entry without a hash (a hardlink to the base install) stays
/// strict, because hashing the base on every launch is the cost this path
/// exists to avoid.
pub(super) fn is_fast_entry_match(path: &Path, entry: &CowEntry, metadata: &fs::Metadata) -> bool
{
    if metadata.len() != entry.bytes
    {
        return false;
    }
    if modified_unix(metadata) == entry.modified_unix
    {
        return true;
    }
    let Some(expected) = entry.sha256.as_deref() else {
        return false;
    };
    return match sha256_file(path)
    {
        Ok(actual) => actual == expected,
        Err(_) => false,
    };
}

/// The link count of a file still shared with the install: its own name and the
/// environment's.
const MIN_SHARED_LINKS: u64 = 2;

/// How many unexpected entries a verification report names.
pub(super) const UNEXPECTED_ENTRY_LIMIT: usize = 200;

/// Compare the environment against its manifest. Base links must still be
/// present, unchanged, and still linked; overlay files must match their hash.
pub(crate) fn verify_environment(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowVerifyReport, AppError>
{
    return verify_environment_with(game_root, profile_name, HashDepth::Full);
}

/// Launch-time verification checks existence, size and mtime without re-reading
/// every byte. A full `environment verify` remains the explicit deep check; an
/// 18 GB environment otherwise spends minutes hashing before the game appears.
pub(crate) fn verify_environment_fast(
    game_root: &Path,
    profile_name: &str,
) -> Result<CowVerifyReport, AppError>
{
    return verify_environment_with(game_root, profile_name, HashDepth::Quick);
}

pub(super) fn verify_environment_with(
    game_root: &Path,
    profile_name: &str,
    depth: HashDepth,
) -> Result<CowVerifyReport, AppError>
{
    let full_hash = depth.is_full();
    let root = environment_root(game_root, profile_name);
    let mut report = CowVerifyReport {
        profile: profile_name.to_string(),
        environment_root: root.display().to_string(),
        ok: true,
        recipe_sha256: String::new(),
        game_version: None,
        missing: Vec::new(),
        changed: Vec::new(),
        unexpected: Vec::new(),
        unsafe_unexpected: Vec::new(),
        notes: Vec::new(),
    };
    let Some(manifest) = read_manifest(game_root, profile_name)? else {
        report.ok = false;
        report.notes.push("environment manifest is missing".to_string());
        return Ok(report);
    };
    report.recipe_sha256 = manifest.recipe_sha256.clone();
    report.game_version = manifest.game_version.clone();
    // Overlay entries are recorded in load order, so the last entry for a path
    // is the one that landed. Earlier providers lost the conflict; verifying
    // their hashes against the winner reports a permanent false mismatch. An
    // overlay also retires the base entry for the same path.
    // Paths are one file whatever their spelling (see `entry_key`).
    let winners: std::collections::BTreeMap<String, &CowEntry> = manifest
        .overlay
        .iter()
        .filter(|entry| entry.kind == CowEntryKind::Overlay)
        .map(|entry| (entry_key(&entry.path), entry))
        .collect();
    for entry in &manifest.base
    {
        if winners.contains_key(&entry_key(&entry.path))
        {
            continue;
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if entry.kind != CowEntryKind::Link && entry.kind != CowEntryKind::Copy && entry.kind != CowEntryKind::Clone
        {
            continue;
        }
        if is_volatile_environment_file(&entry.path)
        {
            continue;
        }
        let relative = entry.path.replace('/', "\\");
        let path = root.join(relative);
        if !path.exists()
        {
            report.missing.push(entry.path.clone());
            continue;
        }
        let metadata = match fs::metadata(&path)
        {
            Ok(metadata) => metadata,
            Err(_) => {
                report.missing.push(entry.path.clone());
                continue;
            }
        };
        // Copies carry a strong hash; a hash mismatch catches an in-place edit
        // even when size and mtime were preserved. Linked files necessarily
        // fall back to size/mtime/link-count (hashing the base is too costly).
        if full_hash
            && let Some(expected) = entry.sha256.as_deref()
        {
            match sha256_file(&path)
            {
                Ok(actual) if actual != expected => {
                    report.changed.push(entry.path.clone());
                    continue;
                }
                Err(_) => {
                    report.changed.push(entry.path.clone());
                    continue;
                }
                Ok(_) => {}
            }
            if metadata.len() != entry.bytes
            {
                report.changed.push(entry.path.clone());
                continue;
            }
        }
        else if !is_fast_entry_match(&path, entry, &metadata)
        {
            report.changed.push(entry.path.clone());
            continue;
        }
        // A linked file must still be shared with the install: a count of one
        // means the link was broken and the file replaced. Any count above
        // that is shared, however many other environments also link it; one
        // deleted dropped the count below the one recorded at build time, and
        // every linked file read as changed, so no launch verified.
        if entry.kind == CowEntryKind::Link && link_count(&path).unwrap_or(0) < MIN_SHARED_LINKS
        {
            report.changed.push(entry.path.clone());
        }
    }
    for entry in winners.values()
    {
        if is_volatile_environment_file(&entry.path)
        {
            continue;
        }
        let relative = entry.path.replace('/', "\\");
        let path = root.join(relative);
        if !path.exists()
        {
            report.missing.push(entry.path.clone());
            continue;
        }
        if full_hash
        {
            match (entry.sha256.as_deref(), sha256_file(&path))
            {
                (Some(expected), Ok(actual)) if expected != actual => {
                    report.changed.push(entry.path.clone());
                }
                (Some(_), Err(_)) => report.changed.push(entry.path.clone()),
                _ => {}
            }
        }
        else
        {
            match fs::metadata(&path)
            {
                Ok(metadata) if is_fast_entry_match(&path, entry, &metadata) => {}
                _ => report.changed.push(entry.path.clone()),
            }
        }
    }
    // Inventory unexpected files, so an injected DLL/ASI cannot disappear from
    // verification just because it is not in the manifest.
    let expected: std::collections::BTreeSet<String> = manifest
        .base
        .iter()
        .chain(manifest.overlay.iter())
        // A file the strategy left out is not part of the environment.
        .filter(|entry| return entry.kind != CowEntryKind::Skip)
        .map(|entry| entry_key(&entry.path))
        .collect();
    if let Ok(files) = collect_files_recursive(&root)
    {
        for file in files
        {
            let Ok(relative) = file.strip_prefix(&root) else {
                continue;
            };
            let relative = relative_string(relative);
            if !expected.contains(&entry_key(&relative))
                && report.unexpected.len() < UNEXPECTED_ENTRY_LIMIT
            {
                note_unexpected_file(relative, &mut report);
            }
        }
    }
    report.unexpected.sort();
    report.unsafe_unexpected.sort();
    if !report.unexpected.is_empty()
    {
        report.notes.push(format!(
            "{} unexpected file(s) under the environment root; they are not part of the \
             manifest",
            report.unexpected.len()
        ));
    }
    if !report.unsafe_unexpected.is_empty()
    {
        report.notes.push(format!(
            "{} unexpected executable/runtime file(s) block verification: {}",
            report.unsafe_unexpected.len(),
            report.unsafe_unexpected.join(", ")
        ));
    }
    report.ok = report.missing.is_empty()
        && report.changed.is_empty()
        && report.unsafe_unexpected.is_empty();
    if !report.ok
    {
        log_warn!(
            "environment `{profile_name}` does not verify: missing={:?} changed={:?} unsafe_unexpected={:?}",
            report.missing,
            report.changed,
            report.unsafe_unexpected
        );
    }
    return Ok(report);
}

/// Record one unexpected environment file, flagging executable/runtime ones.
pub(super) fn note_unexpected_file(relative: String, report: &mut CowVerifyReport)
{
    if is_unsafe_runtime_file(&relative)
    {
        report.unsafe_unexpected.push(relative.clone());
    }
    report.unexpected.push(relative);
}

/// Unexpected content that can execute or change the running game, as opposed
/// to logs, caches and configuration a game legitimately creates.
pub(super) fn is_unsafe_runtime_file(path: &str) -> bool
{
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();
    let extension = name.rsplit('.').next().unwrap_or("");
    // What this game's loaders run as code: only its packages know that.
    let is_declared_code = crate::constants::has_script_extension(&name)
        || crate::constants::has_script_plugin_extension(&name)
        || crate::settings::executable_extensions().iter().any(|known| return known == extension);
    // extension-vocabulary: allow: generic executable and script formats the host verifies in an environment
    return is_declared_code || matches!(
        extension,
        "exe"
            | "dll"
            | "asi"
            | "lua"
            | "vbs"
            | "js"
            | "bat"
            | "cmd"
            | "ps1"
            | "scr"
            | "cpl"
            | "ocx"
            | "sys"
            | "drv"
            | "msi"
    );
}

/// Files the game and its plugins rewrite during a normal session. A launch
/// appends to logs, writes crash dumps and saves settings, so hashing those
/// entries would make every successfully played environment fail the next
/// verification. They are still inventoried as unexpected content when
/// present; only their bytes are not an invariant.
pub(super) fn is_volatile_environment_file(path: &str) -> bool
{
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_ascii_lowercase();
    let extension = name.rsplit('.').next().unwrap_or("");
    if matches!(extension, "log" | "dmp")
    {
        return true;
    }
    // Settings are saved by the program that reads them, during or after a
    // normal session: ReShade's ReShade.ini and preset, ENB's enbseries.ini,
    // ModLoader's modloader.ini, Saints Row 2's juiced.ini, a plugin's own
    // ini. Hashed, the first session that saved one stopped every later
    // launch. A loader proxy's ini stays an invariant: it decides what code
    // loads, and no session rewrites it.
    if extension == "ini"
    {
        return !is_loader_proxy_settings(&name);
    }
    return name == "debug.txt";
}

/// Whether an ini is a loader proxy's own settings, named after it: the
/// Ultimate ASI Loader as `dinput8.dll` reads `dinput8.ini`.
pub(super) fn is_loader_proxy_settings(name: &str) -> bool
{
    let stem = name.strip_suffix(".ini").unwrap_or(name);
    return crate::constants::is_loader_proxy_file_name(&format!("{stem}.dll"));
}
