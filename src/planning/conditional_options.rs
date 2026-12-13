// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{PackageReport, normalize_path};

/// A conditional sentence ("if you need a trainer then copy X as well")
/// offers a component; make it a selectable option so `option <mod> X on`
/// enables it instead of recording a manual obligation.
pub(crate) fn register_conditional_options(report: &mut PackageReport)
{
    let conditional: Vec<String> = report
        .conditional_sources
        .iter()
        .map(|source| normalize_path(source))
        .filter(|source| !source.is_empty() && has_package_source(report, source))
        .collect();
    for source in conditional
    {
        let known = report
            .option_groups
            .iter()
            .any(|option| normalize_path(option).eq_ignore_ascii_case(&source));
        if !known
        {
            report.option_groups.push(source);
        }
    }
}

/// Whether the package has an entry at `source` or below it.
fn has_package_source(report: &PackageReport, source: &str) -> bool
{
    return report.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path);
        return path == source || path.starts_with(&(source.to_string() + "/"));
    });
}
