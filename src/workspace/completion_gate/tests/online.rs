//! Tests of the online item: unacknowledged online mod risk and every declared policy against the game's online posture.

use super::*;

#[test]
fn online_with_mods_is_attention_until_acknowledged()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-gate-online-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    fs::write(root.join("GTA5.exe"), b"exe").fixture("write exe");
    let mut profile = ProfileJson {
        name: "p".to_string(),
        ..Default::default()
    };
    profile.mods.push(ProfileModEntry {
        id: "m".to_string(),
        enabled: true,
        load_order: SAMPLE_LOAD_ORDER,
        config: root.join("missing-mod.json"),
        root_overrides: BTreeMap::new(),
    });
    write_profile_json(&root, &profile).fixture("write profile");
    crate::prelude::set_profile_online_policy(
        &root,
        "p",
        crate::prelude::OnlinePolicy::Online,
    )
    .fixture("set online");
    let mut items = Vec::new();
    collect_online_item(&root, "p", &mut items).fixture("collect");
    let online = items.first().fixture("the online item");
    assert_eq!(online.status, GateStatus::Attention);
    assert!(online.detail.contains("not acknowledged"));
    crate::prelude::set_profile_online_risk_acknowledged(&root, "p", ProfileModActivation::Enabled)
        .fixture("acknowledge");
    let mut items = Vec::new();
    collect_online_item(&root, "p", &mut items).fixture("collect");
    assert_eq!(items.first().fixture("the online item").status, GateStatus::Ok);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn the_online_item_refuses_to_assume_an_undeclared_policy()
{
    use crate::prelude::{OnlinePolicy, OnlineReadiness};
    let online = online_policy_item(
        "GTA V",
        true,
        &["-scofflineonly"],
        OnlinePolicy::Unspecified,
        OnlineReadiness::Unknown,
        "p",
    );
    let status = online.status;
    let detail = online.detail;
    assert_eq!(status, GateStatus::Attention);
    assert!(detail.contains("profile-online p"), "{detail}");
    let online = online_policy_item(
        "GTA V",
        true,
        &["-scofflineonly"],
        OnlinePolicy::SinglePlayer,
        OnlineReadiness::AuthorizedOffline,
        "p",
    );
    let status = online.status;
    let detail = online.detail;
    assert_eq!(status, GateStatus::Ok);
    assert!(detail.contains("-scofflineonly"), "{detail}");
    let online = online_policy_item(
        "GTA IV / EFLC",
        true,
        &[],
        OnlinePolicy::SinglePlayer,
        OnlineReadiness::Unknown,
        "p",
    );
    let status = online.status;
    let detail = online.detail;
    assert_eq!(status, GateStatus::Attention);
    assert!(detail.contains("refused"), "{detail}");
    let online = online_policy_item(
        "GTA San Andreas",
        false,
        &[],
        OnlinePolicy::Unspecified,
        OnlineReadiness::Unknown,
        "p",
    );
    let status = online.status;
    assert_eq!(status, GateStatus::Ok, "San Andreas has no online services");
    let online = online_policy_item(
        "GTA V",
        true,
        &["-scofflineonly"],
        OnlinePolicy::Online,
        OnlineReadiness::Unknown,
        "p",
    );
    let status = online.status;
    let detail = online.detail;
    assert_eq!(status, GateStatus::Attention);
    assert!(detail.contains("unknown"), "{detail}");
    let online = online_policy_item(
        "GTA V",
        true,
        &["-scofflineonly"],
        OnlinePolicy::Online,
        OnlineReadiness::VerifiedClean,
        "p",
    );
    let status = online.status;
    assert_eq!(status, GateStatus::Ok);
    let online = online_policy_item(
        "GTA V",
        true,
        &["-scofflineonly"],
        OnlinePolicy::Online,
        OnlineReadiness::RiskAcknowledged,
        "p",
    );
    let status = online.status;
    let detail = online.detail;
    assert_eq!(status, GateStatus::Ok);
    assert!(detail.contains("acknowledged"), "{detail}");
}
