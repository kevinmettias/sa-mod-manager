use crate::prelude::*;

pub(crate) struct CompletedPlanParts
{
    pub package_id: String,
    pub operations: Vec<InstallOperation>,
    pub warnings: Vec<String>,
}
