//! Semantic merge smoke tests: a package's merge plugin decides the bytes a
//! run, an environment build and a VFS mount plan deploy for a shared target,
//! and the conflict report says so.

mod harness;

#[path = "smoke_merges/fixture.rs"]
mod fixture;
#[path = "smoke_merges/journaled_run.rs"]
mod journaled_run;
#[path = "smoke_merges/refused_answers.rs"]
mod refused_answers;
#[path = "smoke_merges/environment_build.rs"]
mod environment_build;
#[path = "smoke_merges/environment_refresh.rs"]
mod environment_refresh;
#[path = "smoke_merges/mount_plan.rs"]
mod mount_plan;
#[path = "smoke_merges/conflict_report.rs"]
mod conflict_report;
