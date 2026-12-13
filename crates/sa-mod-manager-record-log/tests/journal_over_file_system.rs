//! The journal's write path over the file-system crate's atomic primitives,
//! exercised from outside the crate so only public contracts are used.

use serde::{Deserialize, Serialize};

const JOURNAL_CAP_BYTES: u64 = 1024;
const TOO_SMALL_CAP_BYTES: u64 = 0;

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct Record
{
    state: String,
}

fn fixture_root(name: &str) -> std::path::PathBuf
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-record-log-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create fixture root");
    return root;
}

#[test]
fn a_written_journal_is_the_bytes_the_file_system_wrote()
{
    let root = fixture_root("roundtrip");
    let path = root.join("state").join("transaction.journal");
    let journal = sa_mod_manager_record_log::Journal::new(path.clone());

    assert!(
        journal
            .read::<Record>(JOURNAL_CAP_BYTES)
            .expect("read empty")
            .is_none(),
        "a missing journal reads as absent, not as an error"
    );
    journal
        .write(&Record { state: "running".to_string() })
        .expect("write journal");

    let text = std::fs::read_to_string(&path).expect("read journal bytes");
    assert!(text.ends_with('\n'), "the journal record ends with a newline");
    sa_mod_manager_file_system::write_text_atomic(&path, &text)
        .expect("rewrite the same bytes through the file system");
    let read = journal
        .read::<Record>(JOURNAL_CAP_BYTES)
        .expect("read journal")
        .expect("record");
    assert_eq!(read.state, "running");

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_journal_above_the_cap_is_refused_before_it_is_parsed()
{
    let root = fixture_root("cap");
    let path = root.join("transaction.journal");
    let journal = sa_mod_manager_record_log::Journal::new(path.clone());
    journal
        .write(&Record { state: "running".to_string() })
        .expect("write journal");

    let error = journal
        .read::<Record>(TOO_SMALL_CAP_BYTES)
        .expect_err("the cap refuses the record");
    assert!(error.to_string().contains("above the"), "the error names the cap");

    let _ = std::fs::remove_dir_all(&root);
}
