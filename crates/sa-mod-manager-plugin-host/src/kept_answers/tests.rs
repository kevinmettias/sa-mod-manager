use super::*;
use crate::Codec;

/// A module that reads `names.txt`, looks for `extra.txt` and lists `parts`, and answers
/// with where the item `one` is: at the size of the file, so that another file gives
/// another answer.
const PLACES: &str = r#"(module
    (import "host" "file_size" (func $size (param i32 i32) (result i64)))
    (import "host" "list_directory" (func $list (param i32 i32 i32 i32) (result i32)))
    (memory (export "memory") 2)
    (data (i32.const 0) "names.txt")
    (data (i32.const 16) "extra.txt")
    (data (i32.const 32) "parts")
    (data (i32.const 1024) "{\"identity\":\"size 0, extra 0, parts 0\"}")
    (func (export "alloc") (param i32) (result i32) (i32.const 65536))
    (func (export "run") (param i32 i32) (result i64)
        (i32.store8 (i32.const 1042) (i32.add (i32.const 48) (i32.wrap_i64 (call $size (i32.const 0) (i32.const 9)))))
        (i32.store8 (i32.const 1051) (select (i32.const 49) (i32.const 48) (i64.ge_s (call $size (i32.const 16) (i32.const 9)) (i64.const 0))))
        (i32.store8 (i32.const 1060) (select (i32.const 49) (i32.const 48) (i32.gt_s (call $list (i32.const 32) (i32.const 5) (i32.const 2048) (i32.const 4096)) (i32.const 2))))
        (i64.const RANGE)))"#;

struct Fixture
{
    root: PathBuf,
}

impl Fixture
{
    fn new(module: &str) -> Self
    {
        static NUMBER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("sa-mod-manager-kept-answers-{}-{number}", std::process::id()));
        fs::create_dir_all(root.join("game").join("parts")).expect("the game's folder");
        fs::write(root.join("game").join("names.txt"), "abc").expect("a file");
        let fixture = Self { root };
        fixture.write_module(module);
        return fixture;
    }

    fn write_module(&self, module: &str)
    {
        fs::write(self.module(), wat::parse_str(module).expect("the module compiles")).expect("the module");
    }

    fn module(&self) -> PathBuf
    {
        return self.root.join("codec.wasm");
    }

    fn game(&self, name: &str) -> PathBuf
    {
        return self.root.join("game").join(name);
    }

    fn kept(&self) -> PathBuf
    {
        return self.root.join("kept");
    }

    /// What the module answers, and whether that was a kept answer.
    fn identity(&self) -> (Option<String>, bool)
    {
        let (module, game) = (self.module(), self.root.join("game"));
        let codec = Codec { id: "demo.places", module: &module, contract: "1.0", install_root: &game, kept_in: Some(self.kept()) };
        let before = self.written();
        let identity = codec.source_identity(None, None).expect("the module answers");
        return (identity, before.is_some() && before == self.written());
    }

    fn kept_file(&self) -> PathBuf
    {
        return fs::read_dir(self.kept()).expect("the folder").filter_map(Result::ok).next().expect("a file").path();
    }

    /// When the only kept answer was written.
    fn written(&self) -> Option<std::time::SystemTime>
    {
        let kept: Vec<_> = fs::read_dir(self.kept()).ok()?.filter_map(Result::ok).collect();
        assert_eq!(kept.len(), 1, "one question has one file");
        return kept.first()?.metadata().ok()?.modified().ok();
    }
}

impl Drop for Fixture
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn places() -> String
{
    let length = r#"{"identity":"size 0, extra 0, parts 0"}"#.len();
    // The place of a text and its length are one number for a module.
    return PLACES.replace("RANGE", &((1024_u64 << 32) | u64::try_from(length).expect("a short text")).to_string());
}

#[test]
fn an_answer_is_kept_until_something_changes_that_the_module_looked_at()
{
    let fixture = Fixture::new(&places());
    let told = |words: &str, is_kept: bool| return (Some(words.to_string()), is_kept);
    assert_eq!(fixture.identity(), told("size 3, extra 0, parts 0", false));
    assert_eq!(fixture.identity(), told("size 3, extra 0, parts 0", true));
    fs::write(fixture.game("other.txt"), "nobody asked for it").expect("another file");
    assert_eq!(fixture.identity(), told("size 3, extra 0, parts 0", true), "it never looked there");
    fs::write(fixture.game("names.txt"), "abcde").expect("a longer file");
    assert_eq!(fixture.identity(), told("size 5, extra 0, parts 0", false));
    fs::write(fixture.game("extra.txt"), "x").expect("a new file");
    assert_eq!(fixture.identity(), told("size 5, extra 1, parts 0", false), "it had looked where nothing was");
    fs::write(fixture.game("parts").join("a.txt"), "a").expect("a file in the folder");
    assert_eq!(fixture.identity(), told("size 5, extra 1, parts 1", false), "it had listed the folder");
    assert_eq!(fixture.identity(), told("size 5, extra 1, parts 1", true));
    let kept = fixture.kept_file();
    let name = kept.file_name().expect("a name").to_string_lossy();
    assert!(name.starts_with("demo.places.source_identity.") && name.ends_with(".answer"), "{name}");
}

#[test]
fn a_file_of_the_same_size_from_another_time_is_another_one()
{
    let fixture = Fixture::new(&places());
    fixture.identity();
    assert!(fixture.identity().1);
    let file = fs::File::options().write(true).open(fixture.game("names.txt")).expect("the file");
    file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600)).expect("another time");
    drop(file);
    assert!(!fixture.identity().1);
}

#[test]
fn another_module_is_asked_itself_and_a_broken_file_is_none()
{
    let fixture = Fixture::new(&places());
    fixture.identity();
    fixture.write_module(&places().replace("size 0", "SIZE 0"));
    assert_eq!(fixture.identity(), (Some("SIZE 3, extra 0, parts 0".to_string()), false));
    let kept = fixture.kept_file();
    let bytes = fs::read(&kept).expect("the kept answer");
    for length in [bytes.len().saturating_sub(3), 40, 0]
    {
        fs::write(&kept, bytes.get(..length).expect("a part of it")).expect("a broken file");
        assert_eq!(fixture.identity().0.as_deref(), Some("SIZE 3, extra 0, parts 0"));
    }
    assert_eq!(fs::read(&kept).expect("the kept answer"), bytes, "it was written anew");
}

#[test]
fn only_the_pictures_of_a_memory_are_kept()
{
    let memory: Vec<u8> = (0..=255).collect();
    let text = r#"{"icons":[{"name":"b","rgba_ptr":100,"rgba_len":4},{"name":"a","rgba_ptr":8,"rgba_len":2}]}"#;
    let (moved, kept) = without_the_rest(text, &memory).expect("both are in the memory");
    assert_eq!(kept, [100, 101, 102, 103, 8, 9]);
    let moved: serde_json::Value = serde_json::from_str(&moved).expect("still an answer");
    let places = ["/icons/0/rgba_ptr", "/icons/1/rgba_ptr"].map(|place| return moved.pointer(place).and_then(serde_json::Value::as_u64));
    assert_eq!(places, [Some(0), Some(4)]);
    assert!(without_the_rest(r#"{"image":{"rgba_ptr":250,"rgba_len":8}}"#, &memory).is_none());
    assert_eq!(without_the_rest(r#"{"roads":[]}"#, &memory), Some((r#"{"roads":[]}"#.to_string(), Vec::new())));
}

#[test]
fn a_save_is_never_kept()
{
    assert!(!is_kept(CodecOperation::DecryptSave) && !is_kept(CodecOperation::EncryptSave));
    assert!(is_kept(CodecOperation::Roads) && is_kept(CodecOperation::MapImage));
}

/// A module that wants two surveys, each the size of `names.txt` and `ADDED`, and tells their
/// sum in the world that it puts together from them. What it is asked stands at the end of
/// the request.
const SURVEYED: &str = r#"(module
    (import "host" "file_size" (func $size (param i32 i32) (result i64)))
    (import "host" "read_survey" (func $survey (param i32 i64 i32 i32) (result i32)))
    (memory (export "memory") 2)
    (data (i32.const 0) "names.txt")
    (data (i32.const 1024) "{\"surveys\":{\"count\":2,\"form\":\"FORM\"}}")
    (data (i32.const 2048) "{\"survey\":{\"ptr\":4096,\"len\":4}}")
    (data (i32.const 3072) "{\"world\":{\"ptr\":5120,\"len\":24}}")
    (data (i32.const 5120) "\02")
    (func (export "alloc") (param i32) (result i32) (i32.const 65536))
    (func (export "run") (param $at i32) (param $length i32) (result i64)
        (local $last i32)
        (local.set $last (i32.load8_u (i32.sub (i32.add (local.get $at) (local.get $length)) (i32.const 5))))
        (if (i32.eq (local.get $last) (i32.const 121)) (then
            (i32.store (i32.const 4096) (i32.add (i32.const ADDED) (i32.wrap_i64 (call $size (i32.const 0) (i32.const 9)))))
            (return (i64.or (i64.shl (i64.const 2048) (i64.const 32)) (i64.const 31)))))
        (if (i32.eq (local.get $last) (i32.const 100)) (then
            (drop (call $survey (i32.const 0) (i64.const 0) (i32.const 6144) (i32.const 64)))
            (drop (call $survey (i32.const 1) (i64.const 0) (i32.const 6160) (i32.const 2)))
            (if (i32.ne (call $survey (i32.const 1) (i64.const 2) (i32.const 6162) (i32.const 2)) (i32.const 2)) (then (unreachable)))
            (if (i32.ne (call $survey (i32.const 2) (i64.const 0) (i32.const 0) (i32.const 0)) (i32.const -1)) (then (unreachable)))
            (i32.store (i32.const 5136) (i32.add (i32.load (i32.const 6144)) (i32.load (i32.const 6160))))
            (return (i64.or (i64.shl (i64.const 3072) (i64.const 32)) (i64.const 31)))))
        (i64.or (i64.shl (i64.const 1024) (i64.const 32)) (i64.const LENGTH))))"#;

#[test]
fn surveys_outlive_their_module_until_it_makes_them_otherwise_or_the_file_is_another()
{
    let module = |form: &str, added: u32| return SURVEYED.replace("FORM", form).replace("ADDED", &added.to_string()).replace("LENGTH", &"{\"surveys\":{\"count\":2,\"form\":\"\"}}".len().saturating_add(form.len()).to_string());
    let fixture = Fixture::new(&module("one", 10));
    let sum = || {
        let (module, game) = (fixture.module(), fixture.root.join("game"));
        let codec = Codec { id: "demo.world", module: &module, contract: "1.4", install_root: &game, kept_in: Some(fixture.kept()) };
        return codec.world().expect("the module answers").expect("there is a world").near_only;
    };
    assert_eq!(sum(), 26, "three and ten, twice");
    fixture.write_module(&module("one", 20));
    assert_eq!(sum(), 26, "it says that it makes the same ones");
    fixture.write_module(&module("two", 20));
    assert_eq!(sum(), 46);
    fs::write(fixture.game("names.txt"), "abcd").expect("another file");
    assert_eq!(sum(), 48);
    assert_eq!(fs::read_dir(fixture.kept()).expect("kept").count(), 2, "one file each, and no older ones");
}
