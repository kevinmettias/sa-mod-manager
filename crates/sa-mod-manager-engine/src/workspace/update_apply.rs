use crate::prelude::*;

mod plan_record;
mod batch_record;
mod batch_state;
mod record_store;
mod plan_building;
mod artifact_download;
mod environment_redeploy;
mod item_preconditions;
mod item_recording;
mod batch_completion;
mod batch_execution;
mod rollback;
mod record_pruning;

pub use self::plan_record::UpdatePlan;
pub(crate) use self::plan_record::UpdatePlanItem;
pub use self::batch_record::{UpdateBatch, UpdateBatchItem};
use self::batch_state::BatchState;
use self::record_store::{snapshots_root, plans_root, batches_root, claim_record_id, read_plan, write_batch, read_batch};
pub use self::record_store::{write_update_plan, list_update_batches};
pub use self::record_store::read_update_plan;
pub use self::plan_building::{UpdatePlanRequest, build_update_plan};
use self::artifact_download::plan_download;
use self::environment_redeploy::redeploy_after_batch;
use self::item_preconditions::{failed_dependencies, PlannedItemState, planned_item_state};
use self::item_recording::{BatchItemState, record_applied_import, AppliedImport, mark_batch_item, UpdateItemFailure, set_batch_item};
use self::batch_completion::{finish_update_batch, UpdateBatchFinish};
pub use self::batch_execution::{UpdateApplyProgress, UpdateApplyRequest, apply_update_plan};
pub use self::batch_execution::UpdateApplyReport;
pub use self::rollback::{Redeployment, rollback_update_batch};
pub use self::rollback::UpdateRollbackReport;
pub(crate) use self::record_pruning::prune_records;

#[cfg(test)]
mod tests;
