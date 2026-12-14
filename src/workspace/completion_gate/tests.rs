//! Tests of the completion gate, one file per gate item, and the fixture values they share.

use super::*;
use super::conflicts::{cross_kind_evidence, step_suggestion_evidence};
use super::environment::{EnvironmentGateFacts, environment_gate_status};
use super::online::online_policy_item;
use super::saves::{SaveRootFacts, save_policy_status};
use crate::prelude::state_directory;

mod full_report;
mod corpus;
mod conflicts;
mod deploy;
mod online;
mod saves;
mod environment;
mod evidence_cap;

/// Fixture values: the profile under judgment is what these name.
const SAMPLE_LOAD_ORDER: i32 = 100;
const SAMPLE_SECOND_LOAD_ORDER: i32 = 200;
const SAMPLE_RETENTION: usize = 10;
const SAMPLE_ITEM_COUNT: usize = 14;
const SAMPLE_MANUAL_COUNT: usize = 3;
const SAMPLE_ENTRY_COUNT: usize = 7;
use crate::prelude::{
    ProfileJson, ProfileModActivation, ProfileModEntry, record_deploy_event, write_profile_json,
};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use crate::prelude::FixtureValue;
