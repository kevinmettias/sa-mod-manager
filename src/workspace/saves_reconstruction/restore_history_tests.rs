//! Tests that restore history reads a legacy restore record as a completed restore.

use crate::prelude::{FixtureValue, fs, unix_now};
use super::*;
use std::env;

#[test]
fn a_legacy_restore_record_gains_a_kind()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-restore-history-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let path = provenance_path(&root, "restores.jsonl");
    fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
    // Recorded before kinds existed: the presence of `restored` marks it.
    fs::write(&path, "{\"version\":1,\"snapshot\":\"x\",\"restored\":1}\n")
        .fixture("write fixture");
    let history = restore_history(&root);
    assert_eq!(history.len(), 1);
    assert_eq!(
        history.first().fixture("one record").get("kind"),
        Some(&serde_json::json!("restored"))
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
