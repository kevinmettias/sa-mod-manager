use crate::prelude::*;

pub(crate) struct BuildContext<'a>
{
    pub report: &'a PackageReport,
    pub options: &'a CommandOptions,
    pub placement: &'a PlanPlacement,
    pub package_id: &'a str,
    pub operations: &'a mut Vec<InstallOperation>,
    pub warnings: &'a mut Vec<String>,
}
