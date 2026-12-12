
fn collect_environment_item(
    game_root: &Path,
    profile_name: &str,
    mode: crate::prelude::DeploymentMode,
    items: &mut Vec<GateItem>,
)
{
    if mode != crate::prelude::DeploymentMode::Environment
    {
        items.push(GateItem {
            id: "environment".to_string(),
            title: "Isolated environment is reproducible".to_string(),
            status: GateStatus::Ok,
            detail: format!(
                "profile uses the {} engine; no environment is required",
                mode.as_key()
            ),
            evidence: Vec::new(),
        });
        return;
    }
    let status = match crate::prelude::environment_status(game_root, profile_name)
    {
        Ok(status) => status,
        Err(err) =>
        {
            items.push(GateItem {
                id: "environment".to_string(),
                title: "Isolated environment is reproducible".to_string(),
                status: GateStatus::Attention,
                detail: format!("environment status could not be read: {err}"),
                evidence: Vec::new(),
            });
            return;
        }
    };
    if !status.built
    {
        items.push(GateItem {
            id: "environment".to_string(),
            title: "Isolated environment is reproducible".to_string(),
            status: GateStatus::Attention,
            detail: "the profile uses the environment engine but no environment is built yet; Play builds one on the next launch".to_string(),
            evidence: Vec::new(),
        });
        return;
    }
    let manifest = status.manifest.as_ref();
    let recipe = manifest
        .map(|manifest| manifest.recipe_sha256.as_str())
        .unwrap_or("");
    let game_version = manifest.and_then(|manifest| manifest.game_version.clone());
    let mut notes = Vec::new();
    if status.stale
    {
        notes.push(if status.game_version_changed
        {
            "stale: the installed game version changed"
        }
        else
        {
            "stale: the profile changed"
        });
    }
    if !status.write_isolated
    {
        notes.push("base files are hardlinked (--hardlink), so this is not a write barrier");
    }
    if recipe.is_empty()
    {
        notes.push("no recipe digest (older build; rebuild to record one)");
    }
    let gate_status = environment_gate_status(EnvironmentGateFacts {
        isolated: !status.stale && status.write_isolated,
        stale: status.stale,
        has_recipe: !recipe.is_empty(),
    });
    items.push(GateItem {
        id: "environment".to_string(),
        title: "Isolated environment is reproducible".to_string(),
        status: gate_status,
        detail: format!(
            "environment built at {}; write isolation: {}; recipe: {}; game version: {}{}",
            status.environment_root,
            if status.write_isolated { "full" } else { "partial" },
            if recipe.is_empty() { "missing" } else { recipe },
            game_version.as_deref().unwrap_or("unrecorded"),
            if notes.is_empty()
            {
                String::new()
            }
            else
            {
                format!("; {}", notes.join("; "))
            }
        ),
        evidence: vec![status.environment_root.clone()],
    });
}

struct OnlinePolicyStatus
{
    status: GateStatus,
    detail: String,
}

fn collect_online_item(
    game_root: &Path,
    profile_name: &str,
    items: &mut Vec<GateItem>,
) -> Result<(), AppError>
{
    let Some(install) = crate::prelude::discover_install_at(game_root) else
    {
        items.push(GateItem {
            id: "online".to_string(),
            title: "Online and single-player policy declared".to_string(),
            status: GateStatus::Unknown,
            detail: "no supported game was detected under the game root".to_string(),
            evidence: Vec::new(),
        });
        return Ok(());
    };
    let policy = crate::prelude::profile_online_policy(game_root, profile_name)?;
    let readiness = crate::prelude::profile_online_readiness(game_root, profile_name, policy);
    let online = online_policy_item(install.adapter, policy, readiness, profile_name);
    let mut status = online.status;
    let mut detail = online.detail;
    let mut evidence = vec![
        format!("policy: {}", policy.policy_name()),
        format!("readiness: {}", readiness.label()),
    ];
    if policy == crate::prelude::OnlinePolicy::Online
    {
        let profile = load_profile_for_edit(game_root, profile_name)?;
        let enabled = profile.mods.iter().filter(|entry| entry.enabled).count();
        let acknowledged =
            crate::prelude::is_profile_online_risk_acknowledged(game_root, profile_name);
        evidence.push(format!(
            "{enabled} enabled mod(s); online mod risk acknowledged: {acknowledged}"
        ));
        if enabled > 0 && !acknowledged
        {
            status = GateStatus::Attention;
            detail = format!(
                "{detail}; {enabled} mod(s) are enabled for online play but the risk is not \
                 acknowledged, so managed launches refuse"
            );
        }
        if let Ok(environment) =
            crate::prelude::environment_status(game_root, profile_name)
            && environment.built
        {
            evidence.push(format!(
                "environment write isolation: {}",
                environment.write_isolated
            ));
        }
    }
    items.push(GateItem {
        id: "online".to_string(),
        title: "Online and single-player policy declared".to_string(),
        status,
        detail,
        evidence,
    });
    return Ok(());
}

/// The game's online posture and the profile's declared policy. The manager
/// never bypasses anti-cheat or multiplayer restrictions: it can only say
/// whether a managed launch is substantiated as offline, and refuse when it is
/// not. An undeclared policy on an online-capable game is not safe to assume.
fn online_policy_item(
    adapter: crate::prelude::GameAdapterId,
    policy: crate::prelude::OnlinePolicy,
    readiness: crate::prelude::OnlineReadiness,
    profile_name: &str,
) -> OnlinePolicyStatus
{
    if !adapter.has_online_services()
    {
        return online_status(
            GateStatus::Ok,
            format!(
                "{} has no online services; the profile is single-player by nature",
                adapter.display_name()
            ),
        );
    }
    let verified = adapter.verified_offline_launch_arguments();
    return match policy
    {
        crate::prelude::OnlinePolicy::Online
            if readiness == crate::prelude::OnlineReadiness::VerifiedClean =>
        {
            online_status(
                GateStatus::Ok,
                "profile is declared online and its environment is verified clean: no enabled \
                 mods, no bootstrap loaders, no active session and an unchanged vanilla baseline",
            )
        }
        crate::prelude::OnlinePolicy::Online
            if readiness == crate::prelude::OnlineReadiness::RiskAcknowledged =>
        {
            online_status(
                GateStatus::Ok,
                "profile is declared online; the environment is not verified clean, but the \
                 owner explicitly acknowledged the online-mod risk",
            )
        }
        crate::prelude::OnlinePolicy::Online =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "profile is declared online, but clean-environment readiness is `{}`; \
                     managed launches are refused until a clean baseline is recorded or the \
                     risk is acknowledged with `profile-online {profile_name} online --acknowledge`",
                    readiness.label()
                ),
            )
        }
        crate::prelude::OnlinePolicy::SinglePlayer if !verified.is_empty() =>
        {
            online_status(
                GateStatus::Ok,
                format!(
                    "profile is single-player; managed launches add {}",
                    verified.join(" ")
                ),
            )
        }
        crate::prelude::OnlinePolicy::SinglePlayer =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "profile is single-player, but {} has no verified offline launch; managed launches are refused",
                    adapter.display_name()
                ),
            )
        }
        crate::prelude::OnlinePolicy::Unspecified =>
        {
            online_status(
                GateStatus::Attention,
                format!(
                    "online policy is not declared; {} has online services, so the manager cannot tell whether a managed launch is safe. Declare it with `profile-online {profile_name} single-player|online`",
                    adapter.display_name()
                ),
            )
        }
    };
}

fn online_status(status: GateStatus, detail: impl Into<String>) -> OnlinePolicyStatus
{
    return OnlinePolicyStatus { status, detail: detail.into() };
}

fn is_journal_retained(game_root: &Path, journal: &str) -> bool
{
    let path = Path::new(journal);
    if path.is_absolute()
    {
        return path.is_file();
    }
    return game_root.join(path).is_file();
}

fn journal_name(journal: &str) -> &str
{
    return journal.rsplit('/').next().unwrap_or(journal);
}

fn short_revision(hash: &str) -> &str
{
    let text = hash.strip_prefix("sha256:").unwrap_or(hash);
    return &text[..text.len().min(EVIDENCE_TEXT_CHARS)];
}

fn retained_journals(game_root: &Path) -> usize
{
    let Ok(entries) = std::fs::read_dir(state_directory(game_root).join("journals")) else
    {
        return 0;
    };
    return entries
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("journal"))
        .count();
}

struct SavePolicyStatus
{
    status: GateStatus,
    note: &'static str,
}

/// The install and save-root facts the save policy gate judges.
struct SaveRootFacts
{
    adapter_present: bool,
    has_save_root: bool,
}

fn collect_save_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let policy = resolve_save_policy(game_root, profile_name, &SavePolicyOverrides::default());
    let mode = match policy.mode
    {
        crate::prelude::SaveBackupMode::Off => "off",
        crate::prelude::SaveBackupMode::Snapshot => "snapshot",
        crate::prelude::SaveBackupMode::Prompt => "prompt",
    };
    // A policy alone does not protect anything: the adapter must resolve the
    // save folder the snapshots are taken from.
    let adapter_present = crate::prelude::discover_install_at(game_root).is_some();
    let save_root = policy.save_root.as_ref();
    let save_status = save_policy_status(
        policy.mode,
        SaveRootFacts {
            adapter_present,
            has_save_root: save_root.is_some(),
        },
    );
    let status = save_status.status;
    let note = save_status.note;
    let mut evidence = Vec::new();
    if let Some(root) = save_root
    {
        evidence.push(format!("save root: {}", root.display()));
    }
    evidence.push(format!("backup dir: {}", policy.backup_dir.display()));
    items.push(GateItem {
        id: "saves".to_string(),
        title: "Save protection verified".to_string(),
        status,
        detail: format!("save policy: {mode}, retention {}{note}", policy.retention),
        evidence,
    });
}

/// A policy alone does not protect anything: with a supported install the
/// adapter must resolve the save folder the snapshots are taken from.
fn save_policy_status(
    mode: crate::prelude::SaveBackupMode,
    facts: SaveRootFacts,
) -> SavePolicyStatus
{
    let adapter_present = facts.adapter_present;
    let has_save_root = facts.has_save_root;
    if mode == crate::prelude::SaveBackupMode::Off
    {
        return SavePolicyStatus { status: GateStatus::Attention, note: "; backups are disabled" };
    }
    if !adapter_present
    {
        return SavePolicyStatus { status: GateStatus::Ok, note: "" };
    }
    if !has_save_root
    {
        return SavePolicyStatus {
            status: GateStatus::Attention,
            note: "; no save root resolved, so snapshots cannot be taken (set --save-root)",
        };
    }
    return SavePolicyStatus { status: GateStatus::Ok, note: "" };
}

fn push_manual_items(items: &mut Vec<GateItem>)
{
    for (id, title, detail) in [
        (
            "sessions",
            "Representative game sessions manually validated",
            "only the owner can confirm real gameplay",
        ),
        (
            "fixtures",
            "Regression fixtures established",
            "tracked in docs/plans/stress-test.md and the smoke suite",
        ),
        (
            "unsupported",
            "Remaining unsupported functionality documented",
            "tracked in the stress-test findings and expanded-scope plans",
        ),
    ]
    {
        items.push(GateItem {
            id: id.to_string(),
            title: title.to_string(),
            status: GateStatus::Manual,
            detail: detail.to_string(),
            evidence: Vec::new(),
        });
    }
}

fn summarize_report(items: &[GateItem]) -> GateSummary
{
    let mut summary = GateSummary::default();
    for item in items
    {
        match item.status
        {
            GateStatus::Ok => summary.ok += 1,
            GateStatus::Attention => summary.attention += 1,
            GateStatus::Blocked => summary.blocked += 1,
            GateStatus::Manual => summary.manual += 1,
            GateStatus::Unknown => summary.unknown += 1,
        }
    }
    return summary;
}

/// Markdown rendering for `report gate` and the support bundle's sibling.
pub(crate) fn render_completion_gate_markdown(report: &CompletionGateReport) -> String
{
    let mut text = format!(
        "# Completion gate: {} ({})\n\nGame root: {}\n\nGenerated (unix): {}\n\n",
        report.profile,
        report.adapter.as_deref().unwrap_or("unknown adapter"),
        report.game_root,
        report.generated_unix
    );
    for item in &report.items
    {
        text.push_str(&format!(
            "- [{}] **{}** — {}\n",
            item.status.label(),
            item.title,
            item.detail
        ));
        for evidence in &item.evidence
        {
            text.push_str(&format!("  - {evidence}\n"));
        }
    }
    text.push_str(&format!(
        "\nSummary: {} ok, {} attention, {} blocked, {} manual, {} unknown\n",
        report.summary.ok,
        report.summary.attention,
        report.summary.blocked,
        report.summary.manual,
        report.summary.unknown
    ));
    return text;
}
