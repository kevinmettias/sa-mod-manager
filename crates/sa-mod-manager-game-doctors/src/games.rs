//! One doctor per game, each the whole answer to its package's `diagnose`
//! request.
//!
//! A package's plugin module calls the one that is its own. Nothing here
//! chooses between games, so another game brings its doctor in its own module
//! and changes nothing in this crate.

use crate::diagnose::facts::{Facts, number, strings};
use crate::diagnose::response::Report;
use crate::diagnose::{files, san_andreas};
use crate::finding::Finding;
use crate::saints_row::{SaintsRowContext, SaintsRowEdition, collect_saints_row_findings};
use crate::{DoctorContext, collect_gta_iv_findings, collect_gta_v_findings};
use serde_json::Value;

/// Read the request's facts, let the files under its root be read, and answer
/// with the doctor's report.
fn answer(request: &Value, doctor: impl FnOnce(&Facts<'_>) -> Report) -> Value
{
    let facts = Facts::new(request);
    facts.configure_sandbox();
    return doctor(&facts).into_json();
}

pub fn grand_theft_auto_san_andreas(request: &Value) -> Value
{
    return answer(request, san_andreas::diagnose);
}

pub fn grand_theft_auto_iv(request: &Value) -> Value
{
    return answer(request, |facts| {
        let hint = |names: &[&str]| return facts.hint(names);
        let context = DoctorContext {
            game_root: &facts.path("game_root"),
            runtime_logs: &facts.strings("runtime_logs"),
            provider_hint: &hint,
        };
        return Report::of(collect_gta_iv_findings(&context, &facts.variant_strings("episodes")));
    });
}

pub fn grand_theft_auto_v(request: &Value) -> Value
{
    return answer(request, |facts| {
        let hint = |names: &[&str]| return facts.hint(names);
        let context = DoctorContext {
            game_root: &facts.path("game_root"),
            runtime_logs: &facts.strings("runtime_logs"),
            provider_hint: &hint,
        };
        return Report::of(collect_gta_v_findings(&context));
    });
}

pub fn saints_row_2(request: &Value) -> Value
{
    return answer(request, |facts| {
        return Report::of(saints_row(facts, SaintsRowEdition::Juiced));
    });
}

pub fn saints_row_3(request: &Value) -> Value
{
    return answer(request, |facts| {
        return Report::of(saints_row(facts, SaintsRowEdition::Legacy));
    });
}

pub fn saints_row_3_remastered(request: &Value) -> Value
{
    return answer(request, |facts| {
        return Report::of(saints_row(facts, SaintsRowEdition::Remastered));
    });
}

/// The three Saints Row games share an engine, and their doctors its checks.
fn saints_row(facts: &Facts<'_>, edition: SaintsRowEdition) -> Vec<Finding>
{
    let adopt = facts.section("adopt");
    let limits = facts.section("limits");
    let context = SaintsRowContext {
        game_root: &facts.path("game_root"),
        install_root: &facts.path("install_root"),
        variant_executables: &facts.variant_strings("executables"),
        runtime_patch_names: &strings(adopt, "runtime_patch_names"),
        runtime_patch_prefixes: &strings(adopt, "runtime_patch_prefixes"),
        max_log_tail_bytes: number(limits, "log_tail_bytes"),
        max_control_file_bytes: number(limits, "control_file_bytes"),
        read_text: &files::read_text,
        read_capped: &files::read_capped,
        pe_large_address_aware: &files::pe_large_address_aware,
    };
    return collect_saints_row_findings(&context, edition);
}
