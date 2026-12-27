//! Tests for the Saints Row doctor reports.

use super::*;

#[test]
fn saints_row3_doctor_reports_changelist()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-sr3-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(root.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
    fs::write(root.join("changelist.txt"), "985785\n").expect("write fixture");

    let report = collect_doctor_report(&root).expect("doctor report");
    assert!(report.findings.iter().any(|finding| {
        finding.id == "saints-row.changelist" && finding.title.contains("985785")
    }));
    remove_fixture(&root);
}

#[test]
fn saints_row3_remastered_doctor_reports_cache_archives()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-sr3r-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("cache")).expect("create fixture");
    fs::create_dir_all(root.join("dumps")).expect("create fixture");
    fs::write(root.join("SRTTR.exe"), b"exe").expect("write fixture");
    fs::write(root.join("cache").join("characters.vpp_pc"), b"vpp")
        .expect("write fixture");
    fs::create_dir_all(root.join("dumps").join("SRTTR_20260101-000000"))
        .expect("create fixture");
    let build_id: Vec<u8> = "build-42"
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    fs::write(
        root.join("dumps")
            .join("SRTTR_20260101-000000")
            .join("build_id.txt"),
        build_id,
    )
    .expect("write fixture");

    let report = collect_doctor_report(&root).expect("doctor report");
    assert!(report.findings.iter().any(|finding| {
        finding.id == "saints-row.remastered_archives"
            && finding.detail.contains("1 .vpp_pc")
    }));
    assert!(report.findings.iter().any(|finding| {
        finding.id == "saints-row.crash_dumps" && finding.detail.contains("build-42")
    }));
    remove_fixture(&root);
}

#[test]
fn saints_row2_doctor_notes_juiced_and_mods()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-doctor-sr2-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("Mods").join("SomeMod")).expect("create fixture");
    fs::create_dir_all(root.join("Juiced")).expect("create fixture");
    fs::create_dir_all(root.join("Juiced").join("CrashDumps")).expect("create fixture");
    fs::write(
        root.join("Juiced")
            .join("CrashDumps")
            .join("sr2_pc.exe.20260101120000.dmp"),
        b"dump",
    )
    .expect("write fixture");
    fs::write(
        root.join("Juiced").join("CrashDumps").join("DMPSHERE"),
        b"placeholder",
    )
    .expect("write fixture");
    fs::write(root.join("SR2_pc.exe"), b"exe").expect("write fixture");
    fs::write(root.join("SR2_pc.exe.bak"), b"exe").expect("write fixture");
    fs::create_dir_all(root.join("patches")).expect("create fixture");
    fs::write(root.join("patches").join("xdelta3.exe"), b"exe")
        .expect("write fixture");
    fs::create_dir_all(root.join("Juiced").join("logs")).expect("create fixture");
    fs::write(root.join("Juiced").join("logs").join("LOGSHERE"), b"placeholder")
        .expect("write fixture");
    fs::write(
        root.join("Juiced").join("logs").join("game.log"),
        "loaded mods\nERROR: SomeMod failed to load\n",
    )
    .expect("write fixture");
    fs::write(root.join("Mods").join("SomeMod").join("a.xtbl"), b"x")
        .expect("write fixture");

    let report = collect_doctor_report(&root).expect("doctor report");
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.id == "saints-row.juiced"));
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.id == "saints-row.mods"
            && finding.detail.contains("1 folder(s)")
            && finding.detail.contains("0 Juiced core")));
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.id == "saints-row.patched_exe_backup"));
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.id == "saints-row.patch_assets"));
    assert!(report.findings.iter().any(|finding| {
        finding.id == "saints-row.juiced_logs" && finding.detail.contains("game.log")
    }));
    assert!(report.findings.iter().any(|finding| {
        finding.id == "saints-row.juiced_log_errors"
            && finding
                .evidence
                .iter()
                .any(|line| line.contains("SomeMod failed"))
    }));
    assert!(!report
        .findings
        .iter()
        .any(|finding| finding.id == "saints-row.mods_without_juiced"));
    assert!(report.findings.iter().any(|finding| {
        finding.id == "saints-row.juiced_crash_dumps"
            && finding.title.contains("1 Juiced")
            && finding.detail.contains("2026-01-01 12:00:00")
    }));
    remove_fixture(&root);
}
