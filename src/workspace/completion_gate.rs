use crate::prelude::{AppError, Path, Serialize, unix_now};
use crate::workspace::load_profile_for_edit;

mod inventory;
mod corpus;
mod runtime;
mod evidence_cap;
mod preflight;
mod dependencies;
mod conflicts;
mod deploy;
mod environment;
mod online;
mod saves;
mod manual_items;
mod markdown;

use self::inventory::collect_inventory_items;
use self::corpus::collect_corpus_item;
use self::runtime::collect_runtime_item;
use self::evidence_cap::capped_evidence;
use self::preflight::collect_preflight_item;
use self::dependencies::collect_dependency_item;
use self::conflicts::collect_conflict_item;
use self::deploy::collect_deploy_item;
use self::environment::collect_environment_item;
use self::online::collect_online_item;
use self::saves::collect_save_item;
use self::manual_items::push_manual_items;
pub(crate) use self::markdown::render_completion_gate_markdown;

/// How many sample entries a gate finding's evidence lists.
const EVIDENCE_LIMIT: usize = 5;

/// How one completion-gate item stands, from measured evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum GateStatus
{
    Ok,
    Attention,
    Blocked,
    /// The owner must validate it; the manager cannot measure it.
    Manual,
    /// Not enough evidence yet (for example, no recorded run).
    Unknown,
}

impl GateStatus
{
    pub(crate) fn label(self) -> &'static str
    {
        return match self
        {
            GateStatus::Ok => "ok",
            GateStatus::Attention => "attention",
            GateStatus::Blocked => "blocked",
            GateStatus::Manual => "manual",
            GateStatus::Unknown => "unknown",
        };
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct GateItem
{
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) status: GateStatus,
    pub(crate) detail: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) evidence: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct GateSummary
{
    pub(crate) ok: usize,
    pub(crate) attention: usize,
    pub(crate) blocked: usize,
    pub(crate) manual: usize,
    pub(crate) unknown: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CompletionGateReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    pub(crate) adapter: Option<String>,
    pub(crate) profile: String,
    pub(crate) generated_unix: u64,
    pub(crate) items: Vec<GateItem>,
    pub(crate) summary: GateSummary,
}

/// The per-game completion gate from the project review, measured where the
/// manager can measure it and marked manual where only the owner can decide.
pub(crate) fn collect_completion_gate(
    game_root: &Path,
    profile_name: &str,
) -> Result<CompletionGateReport, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let mut items = Vec::new();
    collect_inventory_items(&profile, &mut items);
    collect_corpus_item(game_root, &profile, &mut items)?;
    collect_runtime_item(game_root, profile_name, &mut items);
    collect_preflight_item(game_root, profile_name, &mut items);
    collect_dependency_item(game_root, profile_name, &mut items)?;
    collect_conflict_item(game_root, profile_name, &mut items)?;
    collect_deploy_item(game_root, profile_name, &mut items);
    collect_environment_item(
        game_root,
        profile_name,
        crate::prelude::profile_deployment(&profile),
        &mut items,
    );
    collect_save_item(game_root, profile_name, &mut items);
    collect_online_item(game_root, profile_name, &mut items)?;
    push_manual_items(&mut items);
    let summary = summarize_report(&items);
    let context = crate::game::GameContext::resolve(game_root);
    let adapter = if let Some(install) = context.install.as_ref()
    {
        Some(install.adapter.as_str().to_string())
    }
    else
    {
        context
            .external_install()
            .map(|external| external.game.as_str().to_string())
    };
    return Ok(CompletionGateReport {
        version: 1,
        game_root: game_root.display().to_string(),
        adapter,
        profile: profile_name.to_string(),
        generated_unix: unix_now(),
        items,
        summary,
    });
}

fn summarize_report(items: &[GateItem]) -> GateSummary
{
    let mut summary = GateSummary::default();
    for item in items
    {
        match item.status
        {
            GateStatus::Ok => summary.ok = summary.ok.saturating_add(1),
            GateStatus::Attention => summary.attention = summary.attention.saturating_add(1),
            GateStatus::Blocked => summary.blocked = summary.blocked.saturating_add(1),
            GateStatus::Manual => summary.manual = summary.manual.saturating_add(1),
            GateStatus::Unknown => summary.unknown = summary.unknown.saturating_add(1),
        }
    }
    return summary;
}

#[cfg(test)]
mod tests;
