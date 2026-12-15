//! Tests of mix plans: ordered replay, the saved document and refusal of a newer version.

use crate::prelude::FixtureValue;
use super::*;

#[test]
fn a_mix_plan_applies_each_pick_in_order()
{
    use crate::prelude::fs;
    let dir = mix_plan_fixture("order");
    let first = dir.join("first.ini");
    let second = dir.join("second.ini");
    fs::write(&first, "[EFFECT]\nSharp=5\nSky=7\n").fixture("write first overlay");
    fs::write(&second, "[EFFECT]\nSharp=9\n").fixture("write second overlay");
    let picks = vec![
        PresetMixPlanPick {
            from: first.display().to_string(),
            only: vec!["EFFECT/Sharp".to_string()],
        },
        PresetMixPlanPick {
            from: second.display().to_string(),
            only: Vec::new(),
        },
    ];
    let (text, reports) = mix_preset_plan("[EFFECT]\nSharp=1\nSky=0\n", &picks)
        .fixture("apply mix plan");
    assert_eq!(text, "[EFFECT]\nSharp=9\nSky=0\n");
    assert_eq!(reports.len(), SAMPLE_DIFF_COUNT);
    let applied: Vec<usize> = reports.iter().map(|report| report.applied).collect();
    assert_eq!(applied, vec![1, 1]);
    fs::remove_dir_all(&dir).fixture("remove fixture");
}

#[test]
fn a_saved_mix_plan_matches_the_reader()
{
    let picks = vec![
        PresetMixPlanPick {
            from: "overlay.ini".to_string(),
            only: vec!["EFFECT/Sharp".to_string()],
        },
        PresetMixPlanPick {
            from: "other.ini".to_string(),
            only: Vec::new(),
        },
    ];
    let document = preset_mix_plan_document(&picks);
    assert_eq!(document.pointer("/version"), Some(&serde_json::json!(1)));
    assert_eq!(document.pointer("/picks/0/from"), Some(&serde_json::json!("overlay.ini")));
    assert_eq!(document.pointer("/picks/0/only/0"), Some(&serde_json::json!("EFFECT/Sharp")));
    assert!(
        document.pointer("/picks/1/only").is_none(),
        "empty only is omitted"
    );
}

#[test]
fn a_newer_mix_plan_version_is_refused()
{
    use crate::prelude::fs;
    let dir = mix_plan_fixture("version");
    let plan_path = dir.join("plan.json");
    fs::write(&plan_path, r#"{"version": 9, "picks": []}"#).fixture("write plan");
    let error = read_preset_mix_plan(&plan_path).expect_err("newer version is refused");
    assert!(
        format!("{error}").contains("newer than this manager supports"),
        "{error}"
    );
    fs::remove_dir_all(&dir).fixture("remove fixture");
}

pub(super) fn mix_plan_fixture(name: &str) -> std::path::PathBuf
{
    use crate::prelude::{env, fs, unix_now};
    let dir = env::temp_dir().join(format!(
        "sa-mix-plan-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&dir).fixture("create fixture dir");
    return dir;
}
