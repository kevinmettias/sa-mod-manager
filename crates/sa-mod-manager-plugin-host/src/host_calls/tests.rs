use super::*;
use crate::{LaidOver, ModuleCall, ReadableFolder, execute_module};

/// The folder as it is, opened for a call.
fn opened(root: &Path) -> OpenFolder
{
    return ReadableFolder::plain(root).opened();
}

#[test]
fn sandbox_filesystem_helpers_are_contained_and_bounded()
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-plugin-host-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(root.join("folder")).expect("create fixture folder");
    std::fs::write(root.join("data.bin"), b"0123456789").expect("write fixture file");
    std::fs::write(root.join("folder").join("a.txt"), b"a").expect("write nested fixture");
    std::fs::write(root.join("folder").join("b.txt"), b"b").expect("write nested fixture");
    let root = root.canonicalize().expect("canonical fixture root");
    assert_eq!(
        contained_file_size(&opened(&root), "data.bin").expect("fixture size"),
        10
    );
    assert_eq!(
        read_contained_range(&opened(&root), "data.bin", 3, 4).expect("fixture range"),
        b"3456"
    );
    assert!(
        read_contained_range(&opened(&root), "data.bin", 100, 4)
            .expect("range past EOF is empty")
            .is_empty()
    );
    assert!(matches!(
        read_contained_range(&opened(&root), "data.bin", -1, 4),
        Err(ReadFileError::Denied)
    ));
    assert!(matches!(
        contained_file_size(&opened(&root), "../outside"),
        Err(ReadFileError::Denied) | Err(ReadFileError::NotFound)
    ));
    let listing = list_contained_directory(&opened(&root), ".").expect("fixture listing");
    let entries: Vec<serde_json::Value> =
        serde_json::from_slice(&listing).expect("listing is JSON");
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries.first().and_then(|entry| entry.get("name")).and_then(serde_json::Value::as_str),
        Some("data.bin")
    );
    assert_eq!(
        entries.get(1).and_then(|entry| entry.get("dir")).and_then(serde_json::Value::as_bool),
        Some(true)
    );
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn sandboxed_modules_can_use_range_reads_sizes_and_directory_listing()
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-plugin-host-abi-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("create fixture root");
    std::fs::write(root.join("data.bin"), b"0123456789").expect("write fixture file");
    let response = r#"{"identity":"ok"}"#;
    let escaped = response.replace('"', "\\\"");
    let wat = format!(
        r#"(module
            (import "host" "file_size" (func $file_size (param i32 i32) (result i64)))
            (import "host" "read_file_range"
                (func $read_range (param i32 i32 i64 i32 i32) (result i32)))
            (import "host" "list_directory"
                (func $list_dir (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (data (i32.const 256) "data.bin")
            (data (i32.const 300) ".")
            (data (i32.const 0) "{escaped}")
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (func (export "run") (param i32 i32) (result i64)
                (local $size i64)
                (local $read i32)
                (local $listed i32)
                (local.set $size (call $file_size (i32.const 256) (i32.const 8)))
                (if (i64.ne (local.get $size) (i64.const 10))
                    (then (unreachable)))
                (local.set $read (call $read_range
                    (i32.const 256) (i32.const 8) (i64.const 3)
                    (i32.const 2048) (i32.const 4)))
                (if (i32.ne (local.get $read) (i32.const 4))
                    (then (unreachable)))
                (local.set $listed (call $list_dir
                    (i32.const 300) (i32.const 1) (i32.const 1024) (i32.const 1000)))
                (if (i32.le_s (local.get $listed) (i32.const 0))
                    (then (unreachable)))
                (i64.const {})))"#,
        response.len()
    );
    let module_path = root.join("abi.wasm");
    std::fs::write(&module_path, wat::parse_str(&wat).expect("compile fixture module"))
        .expect("write fixture module");
    let output = execute_module(
        &module_path,
        "1.0",
        ModuleCall {
            label: "test codec",
            operation: "source_identity",
            folder: ReadableFolder::plain(&root),
            input: "{}",
            surveys: None,
        },
    )
    .expect("sandboxed filesystem calls execute");
    assert_eq!(output.text, response);
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

/// A module that unpacks what lies at byte 5 of `packed.bin` and answers with it. What `call`
/// stands for gets the size of the packed bytes, and behind it `skip` if it takes one. It fails
/// when a stream elsewhere, a path that leaves the folder or a place outside its memory is
/// not refused with the right number.
fn unpacking_module((call, skip): (&str, &str), packed: usize, unpacked: usize) -> String
{
    let import = format!("(import \"host\" \"{call}\" (func $unpack (param i32 i32 i64 i64 {} i32 i32) (result i32)))", if skip.is_empty() { "" } else { "i64" });
    let call = |path: &str, offset: i64, out: i32| return format!("(call $unpack {path} (i64.const {offset}) (i64.const {packed}) {skip} (i32.const {out}) (i32.const {unpacked}))");
    let must_be = |call: String, wanted: i32| return format!("(if (i32.ne {call} (i32.const {wanted})) (then (unreachable)))");
    let file = "(i32.const 256) (i32.const 10)";
    return format!(
        r#"(module
            {import}
            (memory (export "memory") 1)
            (data (i32.const 256) "packed.bin")
            (data (i32.const 300) "../out.bin")
            (func (export "alloc") (param i32) (result i32) (i32.const 4096))
            (func (export "run") (param i32 i32) (result i64)
                {} {} {} {} {}
                (i64.const {unpacked})))"#,
        must_be(call(file, 0, 0), -7),
        must_be(call(file, -1, 0), -6),
        must_be(call("(i32.const 300) (i32.const 10)", 5, 0), -2),
        must_be(call(file, 5, 65_530), -5),
        must_be(call(file, 5, 0), i32::try_from(unpacked).expect("it is short")),
    );
}

#[test]
fn a_module_gets_a_packed_part_of_a_file_unpacked()
{
    let root = std::env::temp_dir().join(format!("sa-mod-manager-plugin-host-unpack-{}", std::process::id()));
    std::fs::create_dir_all(&root).expect("create fixture root");
    let answer = format!(r#"{{"identity":"{}"}}"#, "packed ".repeat(20));
    // Two bytes to skip, and then the answer, all of it new bytes.
    let length = u8::try_from(answer.len().checked_sub(13).expect("it is long")).expect("it is short");
    let lz4 = [&[0xf0, length, b'n', b'o'], answer.as_bytes()].concat();
    let zlib = miniz_oxide::deflate::compress_to_vec_zlib(answer.as_bytes(), 6);
    let raw = miniz_oxide::deflate::compress_to_vec(&[b"no", answer.as_bytes()].concat(), 6);
    for (number, kind, contract, packed) in [(1, ("read_unpacked_range", ""), "1.1", zlib), (2, ("read_lz4_range", "(i64.const 2)"), "1.2", lz4), (3, ("read_deflate_range", "(i64.const 2)"), "1.3", raw)]
    {
        std::fs::write(root.join("packed.bin"), [b"\xf0ont ".to_vec(), packed.clone(), b"behind".to_vec()].concat()).expect("write fixture file");
        let module_path = root.join(format!("unpack-{number}.wasm"));
        std::fs::write(&module_path, wat::parse_str(unpacking_module(kind, packed.len(), answer.len())).expect("compile fixture module")).expect("write fixture module");
        let call = ModuleCall { label: "test codec", operation: "source_identity", folder: ReadableFolder::plain(&root), input: "{}", surveys: None };
        assert_eq!(execute_module(&module_path, contract, call).expect("it unpacks").text, answer);
    }
    std::fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn sha256_window_scan_finds_a_step_aligned_preimage()
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-plugin-host-scan-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("create fixture root");
    let mut contents = vec![0u8; 64];
    let key = [7u8; 32];
    contents.get_mut(16..48).expect("key range").copy_from_slice(&key);
    std::fs::write(root.join("game.bin"), &contents).expect("write fixture file");
    let canonical_root = root.canonicalize().expect("canonical root");
    let fingerprint: [u8; 32] = sha2::Sha256::digest(key).into();
    let found = find_contained_sha256_window(
        &opened(&canonical_root),
        "game.bin",
        0,
        64,
        &fingerprint,
        4,
    )
    .expect("scan succeeds");
    assert_eq!(found, Some(16));
    let missing = [9u8; 32];
    let absent = find_contained_sha256_window(
        &opened(&canonical_root),
        "game.bin",
        0,
        64,
        &missing,
        1,
    )
    .expect("scan succeeds");
    assert_eq!(absent, None);
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn sandboxed_modules_can_hash_files_and_scan_sha256_windows()
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-plugin-host-scan-abi-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("create fixture root");
    let mut contents = vec![0u8; 64];
    let key = [7u8; 32];
    contents.get_mut(16..48).expect("key range").copy_from_slice(&key);
    std::fs::write(root.join("game.bin"), &contents).expect("write fixture file");
    let fingerprint: [u8; 32] = sha2::Sha256::digest(key).into();
    let escaped_fingerprint: String = fingerprint
        .iter()
        .map(|byte| format!("\\{byte:02x}"))
        .collect();
    let response = r#"{"identity":"ok"}"#;
    let escaped = response.replace('"', "\\\"");
    let wat = format!(
        r#"(module
            (import "host" "find_sha256_window"
                (func $find (param i32 i32 i64 i64 i32 i32) (result i64)))
            (import "host" "sha256_file"
                (func $sha (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (data (i32.const 256) "game.bin")
            (data (i32.const 512) "{escaped_fingerprint}")
            (data (i32.const 0) "{escaped}")
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (func (export "run") (param i32 i32) (result i64)
                (local $found i64)
                (local $hashed i32)
                (local.set $found (call $find
                    (i32.const 256) (i32.const 8) (i64.const 0) (i64.const 64)
                    (i32.const 512) (i32.const 4)))
                (if (i64.ne (local.get $found) (i64.const 16))
                    (then (unreachable)))
                (local.set $hashed (call $sha
                    (i32.const 256) (i32.const 8) (i32.const 1024) (i32.const 128)))
                (if (i32.ne (local.get $hashed) (i32.const 71))
                    (then (unreachable)))
                (i64.const {})))"#,
        response.len()
    );
    let module_path = root.join("scan-abi.wasm");
    std::fs::write(&module_path, wat::parse_str(&wat).expect("compile fixture module"))
        .expect("write fixture module");
    let output = execute_module(
        &module_path,
        "1.0",
        ModuleCall {
            label: "test codec",
            operation: "source_identity",
            folder: ReadableFolder::plain(&root),
            input: "{}",
            surveys: None,
        },
    )
    .expect("sandboxed hash calls execute");
    assert_eq!(output.text, response);
    std::fs::remove_dir_all(&root).expect("remove fixture");
}

/// A game folder, and beside it one file a module must not reach.
struct Guarded
{
    outer: PathBuf,
    root: PathBuf,
    secret: PathBuf,
}

impl Guarded
{
    fn new(name: &str) -> Self
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| return duration.as_nanos());
        let outer = std::env::temp_dir()
            .join(format!("sa-mod-manager-guarded-{name}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(outer.join("game")).expect("create the game folder");
        fs::create_dir_all(outer.join("private")).expect("create the folder beside it");
        fs::write(outer.join("game").join("data.bin"), b"game").expect("write a game file");
        let secret = outer.join("private").join("secret.txt");
        fs::write(&secret, b"secret").expect("write the file beside it");
        let root = outer.join("game").canonicalize().expect("canonical game folder");
        return Self { outer, root, secret };
    }

    fn assert_denied(&self, path: &str)
    {
        let root = &opened(&self.root);
        assert!(matches!(read_contained_file(root, path), Err(ReadFileError::Denied)), "read {path}");
        assert!(matches!(contained_file_size(root, path), Err(ReadFileError::Denied)), "size of {path}");
        assert!(matches!(read_contained_range(root, path, 0, 4), Err(ReadFileError::Denied)), "range of {path}");
        assert!(matches!(sha256_contained_file(root, path), Err(ReadFileError::Denied)), "digest of {path}");
        assert!(matches!(list_contained_directory(root, path), Err(ReadFileError::Denied)), "listing of {path}");
    }
}

impl Drop for Guarded
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.outer);
    }
}

#[test]
fn a_path_that_leaves_the_game_folder_is_denied_by_every_file_call()
{
    let folder = Guarded::new("paths");
    assert!(matches!(read_contained_file(&opened(&folder.root), "data.bin"), Ok(bytes) if bytes == b"game"));
    let absolute = folder.secret.display().to_string();
    for path in [
        "../private/secret.txt",
        "./../private/secret.txt",
        "..\\private\\secret.txt",
        &absolute,
        &absolute.replace('\\', "/"),
        "/private/secret.txt",
        "//server/share/secret.txt",
        "C:secret.txt",
    ]
    {
        // Elsewhere than on Windows a drive letter is a plain file name.
        if cfg!(windows) || path != "C:secret.txt"
        {
            folder.assert_denied(path);
        }
    }
}

/// What the host lays over the folder is read from where it lies, and opens
/// nothing else beside the folder.
#[test]
fn a_file_laid_over_the_folder_is_found_there_and_nothing_beside_it()
{
    let guarded = Guarded::new("laid-over");
    let elsewhere = guarded.outer.join("private").join("run.asi");
    fs::write(&elsewhere, b"plugin").expect("write a file of a run");
    let mut laid = LaidOver::default();
    laid.lay("plugins/Fix.asi", elsewhere.clone());
    laid.lay("DATA.bin", elsewhere);
    let folder = ReadableFolder::with(&guarded.root, &laid).opened();
    assert!(matches!(read_contained_file(&folder, "plugins/fix.asi"), Ok(bytes) if bytes == b"plugin"));
    assert!(matches!(contained_file_size(&folder, "data.bin"), Ok(6)), "it stands in for the file of the game");
    let names = |place: &str| {
        let listing = list_contained_directory(&folder, place).expect("a listing");
        let entries: Vec<serde_json::Value> = serde_json::from_slice(&listing).expect("listing is JSON");
        return entries.iter().filter_map(|entry| return Some(entry.get("name")?.as_str()?.to_string())).collect::<Vec<_>>();
    };
    assert_eq!(names("."), ["DATA.bin", "plugins"]);
    assert_eq!(names("plugins"), ["Fix.asi"]);
    assert!(matches!(list_contained_directory(&folder, "absent"), Err(ReadFileError::NotFound)));
    for path in ["../private/secret.txt", "../private/run.asi", "../private"]
    {
        assert!(matches!(read_contained_file(&folder, path), Err(ReadFileError::Denied)), "read {path}");
        assert!(matches!(list_contained_directory(&folder, path), Err(ReadFileError::Denied)), "listing of {path}");
    }
}

/// A link inside the game folder may point anywhere, so what counts is where it
/// ends.
#[test]
fn a_link_out_of_the_game_folder_is_denied_and_one_inside_it_is_followed()
{
    let folder = Guarded::new("links");
    let private = folder.outer.join("private");
    let inside = folder.root.join("textures");
    fs::create_dir_all(&inside).expect("create a folder of the game");
    fs::write(inside.join("map.bin"), b"map").expect("write a game file");
    link_folder(&private, &folder.root.join("out"));
    link_folder(&inside, &folder.root.join("alias"));
    folder.assert_denied("out/secret.txt");
    assert!(matches!(
        list_contained_directory(&opened(&folder.root), "out"),
        Err(ReadFileError::Denied)
    ));
    assert!(matches!(read_contained_file(&opened(&folder.root), "alias/map.bin"), Ok(bytes) if bytes == b"map"));
}

/// A junction, which on Windows anybody may create, unlike a symbolic link.
#[cfg(windows)]
fn link_folder(target: &Path, link: &Path)
{
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .expect("run mklink");
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
}

#[cfg(unix)]
fn link_folder(target: &Path, link: &Path)
{
    std::os::unix::fs::symlink(target, link).expect("create a link");
}
