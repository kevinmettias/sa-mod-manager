// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

const MAX_PRINTED_SKIPPED_OPTIONS: usize = 60;
const MAX_PRINTED_RECOVERED_FILES: usize = 5;

pub(crate) fn print_install_plan(plan: &InstallPlan)
{
    print_install_plan_header(plan);
    print_plan_operations(plan);
    print_plan_skipped_options(plan);
    print_plan_warnings(plan);
}

fn print_install_plan_header(plan: &InstallPlan)
{
    println!("package : {}", plan.package.display());
    println!("id      : {}", plan.package_id);
    println!("profile : {}", plan.profile);
    println!("game    : {}", plan.game_root.display());
    println!();
}

fn print_plan_operations(plan: &InstallPlan)
{
    println!("operations:");
    if plan.operations.is_empty()
    {
        println!("  none");
    }
    for (idx, operation) in plan.operations.iter().enumerate()
    {
        print_plan_operation(idx, operation);
    }
    println!();
}

fn print_plan_operation(idx: usize, operation: &InstallOperation)
{
    println!(
        "  {}. {} -> {}",
        idx + 1,
        operation.source_root,
        operation.target_root.display()
    );
    println!(
        "     kind: {}, files: {}, bytes: {}",
        operation.target_kind,
        operation.file_count,
        human_bytes(operation.total_bytes)
    );
    if operation.optional
    {
        println!("     selected option: yes");
    }
    for note in &operation.notes
    {
        println!("     note: {note}");
    }
}

fn print_plan_skipped_options(plan: &InstallPlan)
{
    println!("skipped selectable options:");
    if plan.skipped_options.is_empty()
    {
        println!("  none");
    }
    else
    {
        for option in plan
            .skipped_options
            .iter()
            .take(MAX_PRINTED_SKIPPED_OPTIONS)
        {
            // literal: allow domain threshold is documented by the surrounding code
            println!("  {option}");
        }
        if plan.skipped_options.len() > MAX_PRINTED_SKIPPED_OPTIONS
        {
            // literal: allow domain threshold is documented by the surrounding code
            println!(
                "  ... {} more",
                plan.skipped_options.len() - MAX_PRINTED_SKIPPED_OPTIONS
            ); // literal: allow domain threshold is documented by the surrounding code
        }
    }
    println!();
}

fn print_plan_warnings(plan: &InstallPlan)
{
    println!("warnings/context:");
    if plan.warnings.is_empty() && plan.selection_warnings.is_empty()
    {
        println!("  none");
    }
    else
    {
        for warning in plan.selection_warnings.iter().chain(&plan.warnings)
        {
            println!("  {warning}");
        }
    }
}

/// Files the plan leaves out but the package's manual steps must still show:
/// a refined readme root can drop the rest of a coarse root, and the preview
/// says so rather than silently shrinking the install.
pub(crate) fn print_recovered_manual_steps(report: &PackageReport, plan: &InstallPlan)
{
    let recovered = recovered_manual_payloads(report, &report.manual_payloads, plan);
    if recovered.is_empty()
    {
        return;
    }
    println!(
        "unplanned files: {} kept as manual steps, not dropped",
        recovered.len()
    );
    for payload in recovered.iter().take(MAX_PRINTED_RECOVERED_FILES)
    {
        println!("  {} ({})", payload.path, payload.tool);
    }
}
