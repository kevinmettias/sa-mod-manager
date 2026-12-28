//! Game-specific findings for Saints Row installs: install files, crash
//! dumps, Juiced logs and loose mods.

use crate::dump_timestamp::format_dump_timestamp;
use crate::files::{collect_files_recursive, count_files};
use crate::finding::{Finding, FindingDraft, Severity};
use crate::juiced_log::collect_saints_row_juiced_log_findings;
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::Path;

/// Which Saints Row game an install holds; each has checks of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaintsRowEdition
{
    /// Saints Row 2, which loads loose mods through the Juiced patch.
    Juiced,
    /// The 32-bit Saints Row: The Third.
    Legacy,
    /// Saints Row: The Third Remastered.
    Remastered,
}

/// Inputs the host resolves before inspecting a Saints Row install.
pub struct SaintsRowContext<'a>
{
    pub game_root: &'a Path,
    /// The discovered install root the variant executables are relative to.
    pub install_root: &'a Path,
    /// Executable relative paths from the discovered install's variants.
    pub variant_executables: &'a [String],
    /// Package-adopted runtime-patch file names and prefixes, lowercased.
    pub runtime_patch_names: &'a [String],
    pub runtime_patch_prefixes: &'a [String],
    pub max_log_tail_bytes: u64,
    pub max_control_file_bytes: u64,
    pub read_text: &'a dyn Fn(&Path) -> String,
    pub read_capped: &'a dyn Fn(&Path, u64) -> Result<String, String>,
    pub pe_large_address_aware: &'a dyn Fn(&Path) -> Option<bool>,
}

pub fn collect_saints_row_findings(
    context: &SaintsRowContext<'_>,
    edition: SaintsRowEdition,
) -> Vec<Finding>
{
    let game_root = context.game_root;
    let mut findings = Vec::new();
    for executable in context.variant_executables
    {
        let path = context.install_root.join(executable);
        if fs::is_file(&path)
        {
            FindingDraft::new(
                "bootstrap",
                &format!("saints-row.{executable}"),
                Severity::Info,
                &format!("{executable} found"),
            )
            .fact("Program", executable.as_str())
            .detail(path.display().to_string())
            .push(&mut findings);
        }
    }
    let packfiles = game_root.join("packfiles").join("pc");
    if fs::is_dir(&packfiles)
    {
        let archives = collect_files_recursive(&packfiles)
            .map(|files| {
                files
                    .iter()
                    .filter(|path| {
                        path.to_string_lossy()
                            .to_ascii_lowercase()
                            .ends_with(".vpp_pc")
                    })
                    .count()
            })
            .unwrap_or(0);
        FindingDraft::new(
            "content",
            "saints-row.packfiles",
            Severity::Info,
            "Packed game archives found",
        )
        .fact("Packed archives", archives.to_string())
        .detail(format!(
            "{archives} .vpp_pc archive(s) under {}; the manager does not edit VPP/xdelta archives — import loose results instead",
            packfiles.display()
        ))
        .push(&mut findings);
    }
    let remastered_cache = game_root.join("cache");
    if fs::is_dir(&remastered_cache)
    {
        let archives = collect_files_recursive(&remastered_cache)
            .map(|files| {
                files
                    .iter()
                    .filter(|path| {
                        path.to_string_lossy()
                            .to_ascii_lowercase()
                            .ends_with(".vpp_pc")
                    })
                    .count()
            })
            .unwrap_or(0);
        FindingDraft::new(
            "content",
            "saints-row.remastered_archives",
            Severity::Info,
            "Remastered cache archives found",
        )
        .fact("Remastered archives", archives.to_string())
        .detail(format!(
            "{archives} .vpp_pc archive(s) under {}; archive edits stay manual (OpenIV is not used for Saints Row)",
            remastered_cache.display()
        ))
        .push(&mut findings);
    }
    let dumps = game_root.join("dumps");
    if let Ok(entries) = fs::read_dir(&dumps)
    {
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        if !names.is_empty()
        {
            let newest = names.last().cloned().unwrap_or_default();
            let build_id = (context.read_text)(&dumps.join(&newest).join("build_id.txt"));
            let build_note = if build_id.is_empty()
            {
                String::new()
            }
            else
            {
                format!(" (game build {build_id})")
            };
            let stamp = format_dump_timestamp(&newest)
                .map(|stamp| format!(" ({stamp})"))
                .unwrap_or_default();
            FindingDraft::new(
                "content",
                "saints-row.crash_dumps",
                Severity::Info,
                &format!("{} crash dump(s) found", names.len()),
            )
            .detail(format!(
                "Newest: {newest}{stamp}{build_note} in {}; dumps are written after a crash — remove old ones, and check the last-changed mod if crashes are recent.",
                dumps.display()
            ))
            .push(&mut findings);
        }
    }
    let is_runtime_patch = |name: &str| {
        let lower = name.to_ascii_lowercase();
        return context.runtime_patch_names.iter().any(|known| known == &lower)
            || context
                .runtime_patch_prefixes
                .iter()
                .any(|prefix| lower.starts_with(prefix));
    };
    let mods = game_root.join("mods");
    if fs::is_dir(&mods)
    {
        let folder_names: Vec<String> = fs::read_dir(&mods)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| fs::is_dir(&entry.path()))
                    .map(|entry| entry.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        let juiced_core = folder_names
            .iter()
            .filter(|name| is_runtime_patch(name))
            .count();
        FindingDraft::new(
            "content",
            "saints-row.mods",
            Severity::Info,
            "Loose mods folder found",
        )
        .fact("Loose mods", format!("{} files in {} folders", count_files(&mods), folder_names.len()))
        .detail(format!(
            "{} file(s) across {} folder(s) ({} Juiced core) under {}",
            count_files(&mods),
            folder_names.len(),
            juiced_core,
            mods.display()
        ))
        .push(&mut findings);
    }
    // Juiced is the SR2 patch that loads Mods/<folder> content.
    if edition == SaintsRowEdition::Juiced
    {
        let juiced = fs::is_dir(&game_root.join("Juiced"))
            || fs::is_file(&game_root.join("juiced.ini"))
            || fs::is_file(&game_root.join("JuicedPatch.exe"))
            || fs::is_file(&game_root.join("JuicedSteamXDel.bat"));
        if juiced
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.juiced",
                Severity::Info,
                "Juiced patch detected",
            )
            .fact("Juiced", "installed")
            .detail("SR2 loads Mods/<folder> content through Juiced.")
            .push(&mut findings);
        }
        let unpatched_backup = fs::is_file(&game_root.join("SR2_pc.exe.bak"))
            || fs::is_file(&game_root.join("sr2_pc_unpatched.exe"));
        if unpatched_backup
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.patched_exe_backup",
                Severity::Info,
                "Unpatched executable backup present",
            )
            .fact("Unpatched program", "kept as a backup")
            .detail(
                "A patch replaced SR2_pc.exe and kept the original as SR2_pc.exe.bak / sr2_pc_unpatched.exe.",
            )
            .push(&mut findings);
        }
        let xdelta = game_root.join("patches").join("xdelta3.exe");
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if fs::is_file(&xdelta) || fs::is_dir(&game_root.join("patches"))
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.patch_assets",
                Severity::Info,
                "Juiced patch assets present",
            )
            .fact("Patch files", "present")
            .detail(
                "patches/ holds the xdelta patcher and .vcdiff data; the manager never edits the executable or applies patches itself.",
            )
            .push(&mut findings);
        }
        // The 4GB/LAA flag matters for memory-heavy mods; Juiced usually sets it.
        if let Some(laa) = (context.pe_large_address_aware)(&game_root.join("SR2_pc.exe"))
        {
            if laa
            {
                FindingDraft::new(
                    "bootstrap",
                    "saints-row.laa",
                    Severity::Info,
                    "SR2_pc.exe is large-address-aware",
                )
                .fact("4 GB patch", "applied")
                .detail("The 4GB address-space patch is applied.")
                .push(&mut findings);
            }
            else
            {
                FindingDraft::new(
                    "bootstrap",
                    "saints-row.laa_missing",
                    Severity::Warning,
                    "SR2_pc.exe is not large-address-aware",
                )
                .detail(
                    "Memory-heavy mods may crash without the 4GB patch; Juiced or a LAA patcher enables it.",
                )
                .fix("Apply the 4GB/LAA patch with the game's own tool; the manager never patches the executable.")
                .push(&mut findings);
            }
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if fs::is_dir(&mods) && !juiced && count_files(&mods) > 0
        {
            FindingDraft::new(
                "content",
                "saints-row.mods_without_juiced",
                Severity::Warning,
                "Mods/ has content but the Juiced patch was not found",
            )
            .detail(
                "SR2 does not load Mods/ folders on its own; those mods will not load without Juiced.",
            )
            .push(&mut findings);
        }
        let crash_dumps = game_root.join("Juiced").join("CrashDumps");
        if let Ok(entries) = fs::read_dir(&crash_dumps)
        {
            let mut dumps: Vec<String> = entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .filter(|name| name.to_ascii_lowercase().ends_with(".dmp"))
                .collect();
            dumps.sort();
            if !dumps.is_empty()
            {
                let newest = dumps.last().cloned().unwrap_or_default();
                let stamp = format_dump_timestamp(&newest)
                    .map(|stamp| format!(" ({stamp})"))
                    .unwrap_or_default();
                FindingDraft::new(
                    "content",
                    "saints-row.juiced_crash_dumps",
                    Severity::Info,
                    &format!("{} Juiced crash dump(s) found", dumps.len()),
                )
                .detail(format!(
                    "Newest: {newest}{stamp} in {}; a crash shortly after installing a Mods/ folder usually points at that mod.",
                    crash_dumps.display()
                ))
                .push(&mut findings);
            }
        }
        collect_saints_row_juiced_log_findings(context, &mut findings);
    }
    // Legacy SR3 is 32-bit too; both launch targets benefit from the 4GB flag.
    if edition == SaintsRowEdition::Legacy
    {
        let changelist = (context.read_capped)(
            &game_root.join("changelist.txt"),
            context.max_control_file_bytes,
        )
        .map(|text| text.trim().to_string())
        .unwrap_or_default();
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if !changelist.is_empty() && changelist.chars().all(|character| character.is_ascii_digit())
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.changelist",
                Severity::Info,
                &format!("Steam changelist {changelist}"),
            )
            .fact("Steam changelist", changelist)
            .detail("Build marker shipped beside SaintsRowTheThird.exe.")
            .push(&mut findings);
        }
        for exe in ["SaintsRowTheThird.exe", "SaintsRowTheThird_DX11.exe"]
        {
            let path = game_root.join(exe);
            if !fs::is_file(&path)
            {
                continue;
            }
            let Some(laa) = (context.pe_large_address_aware)(&path) else
            {
                continue;
            };
            let id = format!(
                "saints-row.laa.{}",
                exe.trim_end_matches(".exe").to_ascii_lowercase()
            );
            if laa
            {
                FindingDraft::new(
                    "bootstrap",
                    &id,
                    Severity::Info,
                    &format!("{exe} is large-address-aware"),
                )
                .fact(format!("4 GB patch, {exe}"), "applied")
                .detail("The 4GB address-space patch is applied.")
                .push(&mut findings);
            }
            else
            {
                FindingDraft::new(
                    "bootstrap",
                    &id,
                    Severity::Warning,
                    &format!("{exe} is not large-address-aware"),
                )
                .detail("Memory-heavy mods may crash without the 4GB patch.")
                .fix("Apply the 4GB/LAA patch with the game's own tool; the manager never patches the executable.")
                .push(&mut findings);
            }
        }
    }
    for proxy in ["d3d9.dll", "JuicedPatch.exe", "JuicedPatch.dll"]
    {
        if fs::is_file(&game_root.join(proxy))
        {
            FindingDraft::new(
                "bootstrap",
                &format!("saints-row.{proxy}"),
                Severity::Info,
                &format!("{proxy} present (proxy/loader)"),
            )
            .fact(proxy, "present")
            .detail("Treated as a bootstrap file; the manager will not overwrite it automatically.")
            .push(&mut findings);
        }
    }
    return findings;
}
