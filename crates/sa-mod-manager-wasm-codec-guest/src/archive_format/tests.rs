//! Tests for the format-neutral part: choosing the format and reading edits.

use super::*;
use sa_mod_manager_archive_plan::{ArchiveEntry, EditedEntry, check_edits};

/// A format of one entry, `only.bin`, that is the whole file after the magic.
const WHOLE_FILE: ArchiveFormat = ArchiveFormat {
    recognises: |head| return head == b"WHOL",
    list: |archive| {
        let length = archive.path.metadata().map_err(|error| return error.to_string())?.len();
        return Ok(ArchiveListing {
            entries: vec![ArchiveEntry { name: "only.bin".to_string(), offset: 4, length: length.saturating_sub(4), packed: false }],
            problems: Vec::new(),
        });
    },
    plan: |_, edits| {
        check_edits(edits)?;
        let length = edits.first().ok_or("no edit")?.length;
        return Ok(EditPlan {
            prefix: b"WHOL".to_vec(),
            segments: vec![EditSegment::Payload { edit: 0, offset: 0, length }],
            entries: vec![EditedEntry { name: "only.bin".to_string(), replaced: true }],
        });
    },
    remove: None,
};

struct Fixture
{
    folder: PathBuf,
}

impl Fixture
{
    fn new(name: &str, bytes: &[u8]) -> Self
    {
        let folder = std::env::temp_dir().join(format!("sa-mod-manager-archive-format-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("create the fixture folder");
        std::fs::write(folder.join("models.bin"), bytes).expect("write the archive");
        return Self { folder };
    }

    fn ask(&self, mut request: Value) -> Value
    {
        let fields = request.as_object_mut().expect("a request is an object");
        fields.insert("root".to_string(), json!(self.folder.to_string_lossy()));
        fields.insert("path".to_string(), json!(self.folder.join("models.bin").to_string_lossy()));
        return answer(&request, &[WHOLE_FILE]);
    }
}

impl Drop for Fixture
{
    fn drop(&mut self)
    {
        std::fs::remove_dir_all(&self.folder).expect("remove the fixture folder");
    }
}

/// Why the request was refused, or nothing when it was answered.
fn refusal(answer: &Value) -> &str
{
    return answer.get("error").and_then(Value::as_str).unwrap_or_default();
}

#[test]
fn an_archive_is_listed_and_planned_by_the_format_its_head_names()
{
    let fixture = Fixture::new("known", b"WHOLdata");
    let listing = fixture.ask(json!({ "action": "verify" }));
    let entries = json!([{ "name": "only.bin", "offset": 4, "length": 4, "packed": false }]);
    assert_eq!(listing.get("entries"), Some(&entries), "{listing}");
    let plan = fixture.ask(json!({
        "action": "plan_replace",
        "edits": [{ "entry": "ONLY.bin", "payload_bytes": 9, "payload_head_hex": "00ff" }],
    }));
    let expected = json!({
        "prefix_hex": "57484f4c",
        "segments": [{ "kind": "payload", "edit": 0, "offset": 0, "length": 9 }],
        "edits": [{ "entry": "only.bin", "replaced": true }],
    });
    assert_eq!(plan, expected);
}

#[test]
fn an_archive_of_no_known_format_is_refused_with_its_first_bytes()
{
    let answer = Fixture::new("unknown", b"what is this").ask(json!({ "action": "verify" }));
    assert!(refusal(&answer).contains("77686174"), "{answer}");
}

#[test]
fn edits_that_cannot_be_read_are_refused_with_the_reason()
{
    let fixture = Fixture::new("edits", b"WHOLdata");
    for (request, reason) in [
        (json!({ "action": "plan_replace" }), "no `edits`"),
        (json!({ "action": "plan_replace", "edits": [] }), "no entry"),
        (json!({ "action": "plan_replace", "edits": [{ "entry": "a" }] }), "payload_bytes"),
        (
            json!({ "action": "plan_replace", "edits": [{ "entry": "a", "payload_bytes": 1, "payload_head_hex": "f" }] }),
            "hexadecimal",
        ),
        (
            json!({ "action": "plan_replace", "edits": [
                { "entry": "a", "payload_bytes": 1 }, { "entry": "A", "payload_bytes": 1 },
            ] }),
            "twice",
        ),
        (json!({ "action": "erase" }), "unknown archive_format action"),
    ]
    {
        let answer = fixture.ask(request);
        assert!(refusal(&answer).contains(reason), "{reason}: {answer}");
    }
}
