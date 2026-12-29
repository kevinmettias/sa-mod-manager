mod gta_v;
mod saints_row_2;
mod saints_row_3;

use super::*;
use crate::package_store::{CodecIds, MODULE_CONTRACT};
use crate::world_map::drawing::Corner;
use std::path::PathBuf;

fn wat_text(text: &str) -> String
{
    return text.replace('\\', "\\\\").replace('"', "\\\"");
}

fn sandbox_fixture(name: &str, wat: &str) -> PathBuf
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-codec-sandbox-{name}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("create sandbox fixture root");
    let path = root.join("codec.wasm");
    std::fs::write(&path, wat).expect("write codec fixture");
    return path;
}

fn unnamed(worlds: &[[f64; 2]]) -> Vec<MarkerPosition>
{
    return worlds.iter().map(|world| MarkerPosition { id: None, world: *world, ..MarkerPosition::default() }).collect();
}

#[test]
fn answers_are_kept_with_the_other_state_of_the_game()
{
    let root = std::env::temp_dir().join(format!("sa-mod-manager-kept-answers-of-{}", std::process::id()));
    let [game, unmanaged] = ["game", "game/episodes"].map(|name| return root.join(name));
    std::fs::create_dir_all(&unmanaged).expect("the game's folder");
    assert_eq!(kept_answers_of(&game), None, "the manager has no state of it");
    let state = state_directory(&game);
    let as_played = state.join("deployments").join("default").join("root");
    std::fs::create_dir_all(&as_played).expect("the game as a profile has it");
    let kept = Some(state.join("cache").join("answers"));
    assert_eq!(kept_answers_of(&game), kept);
    assert_eq!(kept_answers_of(&as_played), kept);
    assert_eq!(kept_answers_of(&unmanaged), None, "a game inside another one has a state of its own");
    std::fs::remove_dir_all(&root).expect("remove the folder");
}

/// The declaration of a package that answers every operation with one module.
fn codec(id: &str, module_path: PathBuf) -> CodecSpec
{
    return CodecSpec {
        ids: CodecIds::One(CodecId::parse(id).expect("valid codec id")),
        module: "codec.wasm".to_string(),
        contract: "1.0".to_string(),
        module_path,
        operations: CodecOperation::ALL.to_vec(),
    };
}

impl CodecSet
{
    /// The codecs of a package that comes with the program.
    pub(crate) fn of_bundled(id: &str) -> Self
    {
        let packages = crate::package_store::platform_packages().expect("the bundled packages");
        let codecs = packages.codecs_of(id);
        assert!(!codecs.codecs.is_empty(), "`{id}` has codecs");
        return codecs;
    }
}

fn decode_wat(response: &str) -> String
{
    let escaped = wat_text(response);
    let length = response.len();
    return format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{escaped}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {length})))"#
    );
}

#[test]
fn a_codec_a_package_declares_runs_in_the_sandbox()
{
    let module_path = sandbox_fixture("decrypt", &decode_wat(r#"{"bytes_hex":"6869"}"#));
    let root = module_path.parent().expect("fixture root").to_path_buf();
    let codecs = CodecSet { codecs: vec![codec("seventh.save", module_path)] };
    let decoded = codecs
        .decrypt_save("seventh.save", Path::new("."), &[1, 2])
        .expect("sandboxed codec executes")
        .expect("codec returns bytes");
    assert_eq!(decoded, b"hi");
    let encoded = codecs
        .encrypt_save("seventh.save", Path::new("."), &[1, 2])
        .expect("sandboxed codec executes")
        .expect("codec returns a save file");
    assert_eq!(encoded, b"hi");
    std::fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_plugin_with_an_incompatible_contract_is_refused_at_runtime()
{
    let plugin = crate::package_store::ExternalPluginSpec {
        id: CodecId::parse("seventh.validator").expect("valid plugin id"),
        module: "plugins/validator.wasm".to_string(),
        contract: "2.0".to_string(),
        operations: vec!["validate_proposal".to_string()],
        module_path: PathBuf::from("missing.wasm"),
    };
    let error = CodecSet::invoke_plugin(
        &plugin,
        Path::new("."),
        crate::PluginOperation::ValidateProposal.id(),
        &serde_json::json!({}),
    )
    .expect_err("an incompatible plugin contract is refused before execution");
    assert!(error.to_string().contains("not supported") && error.to_string().contains("2.0"), "{error}");
}

#[test]
fn a_package_declared_plugin_operation_runs_in_the_sandbox()
{
    let module_path = sandbox_fixture(
        "plugin",
        &decode_wat(r#"{"accepted":true,"reason":"ok"}"#),
    );
    let root = module_path.parent().expect("fixture root").to_path_buf();
    let plugin = crate::package_store::ExternalPluginSpec {
        id: CodecId::parse("seventh.validator").expect("valid plugin id"),
        module: "plugins/validator.wasm".to_string(),
        contract: MODULE_CONTRACT.to_string(),
        operations: vec!["validate_proposal".to_string()],
        module_path,
    };
    let response = CodecSet::invoke_plugin(
        &plugin,
        &root,
        crate::PluginOperation::ValidateProposal.id(),
        &serde_json::json!({ "proposal": { "plan_digest": "abc" } }),
    )
    .expect("plugin executes in the sandbox");
    assert_eq!(
        response.get("accepted").and_then(serde_json::Value::as_bool),
        Some(true)
    );
    std::fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_plugin_reads_only_contained_install_files()
{
    let response = r#"{"accepted":true}"#;
    let escaped_response = wat_text(response);
    let response_length = response.len();
    let module_wat = |relative: &str| {
        let escaped_path = wat_text(relative);
        return format!(
            r#"(module
                (import "host" "read_file" (func $read_file (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (data (i32.const 0) "{escaped_response}")
                (data (i32.const 256) "{escaped_path}")
                (func (export "run") (param i32 i32) (result i64)
                    (if (i32.lt_s
                            (call $read_file (i32.const 256) (i32.const {}) (i32.const 512) (i32.const 16))
                            (i32.const 0))
                        (then (unreachable)))
                    (i64.const {response_length})))"#,
            relative.len()
        );
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-plugin-read-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("create install fixture");
    std::fs::write(root.join("data.txt"), b"sample").expect("write install fixture");
    let plugin_for = |name: &str, relative: &str| {
        let module_path = root.join(name);
        std::fs::write(&module_path, module_wat(relative)).expect("write plugin module");
        return crate::package_store::ExternalPluginSpec {
            id: CodecId::parse("seventh.reader").expect("valid plugin id"),
            module: name.to_string(),
            contract: MODULE_CONTRACT.to_string(),
            operations: vec!["validate_proposal".to_string()],
            module_path,
        };
    };
    let allowed = plugin_for("allowed.wasm", "data.txt");
    let response = CodecSet::invoke_plugin(
        &allowed,
        &root,
        crate::PluginOperation::ValidateProposal.id(),
        &serde_json::json!({ "proposal": {} }),
    )
    .expect("a contained read succeeds");
    assert_eq!(
        response.get("accepted").and_then(serde_json::Value::as_bool),
        Some(true)
    );
    let denied = plugin_for("denied.wasm", "../outside.txt");
    let error = CodecSet::invoke_plugin(
        &denied,
        &root,
        crate::PluginOperation::ValidateProposal.id(),
        &serde_json::json!({ "proposal": {} }),
    )
    .expect_err("a path outside the install root is refused");
    assert!(error.to_string().contains("execution failed"), "{error}");
    std::fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_codec_without_the_contract_exports_fails_explicitly()
{
    let module_path = sandbox_fixture("empty", "\0asm\x01\0\0\0");
    let root = module_path.parent().expect("fixture root").to_path_buf();
    let codecs = CodecSet { codecs: vec![codec("seventh.save", module_path)] };
    let error = codecs
        .decrypt_save("seventh.save", Path::new("."), &[])
        .expect_err("an empty module cannot satisfy the codec contract");
    assert!(error.to_string().contains("sandbox"), "{error}");
    std::fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_codec_reads_only_contained_install_files()
{
    let escaped_response = wat_text(r#"{"identity":"file-ok"}"#);
    let response_length = r#"{"identity":"file-ok"}"#.len();
    let module_wat = |relative: &str| {
        let escaped_path = wat_text(relative);
        return format!(
            r#"(module
                (import "host" "read_file" (func $read_file (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (data (i32.const 0) "{escaped_response}")
                (data (i32.const 256) "{escaped_path}")
                (func (export "run") (param i32 i32) (result i64)
                    (if (i32.lt_s
                            (call $read_file (i32.const 256) (i32.const {}) (i32.const 512) (i32.const 16))
                            (i32.const 0))
                        (then (unreachable)))
                    (i64.const {response_length})))"#,
            relative.len()
        );
    };
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-codec-read-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create install fixture");
    std::fs::write(root.join("data.txt"), b"sample").expect("write install fixture");
    let allowed_path = root.join("codec.wasm");
    std::fs::write(&allowed_path, module_wat("data.txt")).expect("write allowed module");
    let codecs = CodecSet { codecs: vec![codec("seventh.source", allowed_path)] };
    assert_eq!(
        codecs
            .source_identity("seventh.source", &root, None, None)
            .expect("sandboxed source identity succeeds"),
        Some("file-ok".to_string())
    );
    let denied_path = root.join("denied.wasm");
    std::fs::write(&denied_path, module_wat("../outside.txt")).expect("write denied module");
    let codecs = CodecSet { codecs: vec![codec("seventh.denied", denied_path)] };
    let error = codecs
        .source_identity("seventh.denied", &root, None, None)
        .expect_err("a path outside the install root is refused");
    assert!(error.to_string().contains("execution failed"), "{error}");
    std::fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn the_official_positions_codec_runs_as_a_sandboxed_wasm_module()
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-wasm-codec-official-{}-{nanos}",
        std::process::id()
    ));
    let script = root.join("data").join("script");
    std::fs::create_dir_all(&script).expect("create install fixture");
    // CREATE_OYSTER_PICKUP 1.5 -2.5 0.0 -> global variable
    let mut call = vec![0x5a, 0x09];
    for value in [1.5f32, -2.5, 0.0]
    {
        call.push(6);
        call.extend_from_slice(&value.to_le_bytes());
    }
    call.extend_from_slice(&[2, 0x98, 0x2e]);
    std::fs::write(script.join("main.scm"), &call).expect("write fixture");
    let codecs = CodecSet::of_bundled("gta-sa");
    let identity = codecs
        .source_identity("gta-sa.oyster-positions", &root, None, None)
        .expect("embedded wasm codec executes")
        .expect("source identity present");
    assert_eq!(identity, sa_mod_manager_content_identity::sha256_bytes(&call));
    assert_eq!(
        codecs
            .marker_positions("gta-sa.oyster-positions", &root)
            .expect("embedded wasm codec marker positions"),
        Some(vec![MarkerPosition { world: [1.5, -2.5], height: Some(0.0), ..MarkerPosition::default() }])
    );
    for (codec, reason) in [
        ("gta-sa.snapshot-positions", "creates no snapshots"),
        ("gta-sa.seventh-positions", "names no collectible"),
    ]
    {
        let error = codecs.marker_positions(codec, &root).expect_err("nothing found is refused");
        assert!(error.to_string().contains(reason), "{codec}: {error}");
    }
    std::fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_codec_response_is_validated()
{
    let module_path = sandbox_fixture(
        "bad-map",
        &decode_wat(r#"{"image":{"width":2,"height":1,"rgba_hex":"00000000"}}"#),
    );
    let root = module_path.parent().expect("fixture root").to_path_buf();
    let codecs = CodecSet { codecs: vec![codec("seventh.bad", module_path)] };
    let error = codecs
        .map_image("seventh.bad", Path::new("."), None, None)
        .expect_err("mismatched image payload is rejected");
    assert!(error.to_string().contains("rgba"), "{error}");
    std::fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn every_structured_answer_of_a_codec_is_read()
{
    let map_path = sandbox_fixture(
        "map",
        &decode_wat(r#"{"image":{"width":1,"height":1,"rgba_hex":"ff0000ff"}}"#),
    );
    let map_root = map_path.parent().expect("fixture root").to_path_buf();
    let item_path = sandbox_fixture("items", &decode_wat(r#"{"items":[["a","Alpha"]]}"#));
    let item_root = item_path.parent().expect("fixture root").to_path_buf();
    let marker_path = sandbox_fixture("markers", &decode_wat(r#"{"positions":[[1.5,2.5]]}"#));
    let marker_root = marker_path.parent().expect("fixture root").to_path_buf();
    let codecs = CodecSet { codecs: vec![codec("seventh.map", map_path), codec("seventh.items", item_path), codec("seventh.markers", marker_path)] };
    let image = codecs
        .map_image("seventh.map", Path::new("."), Some([2, 3]), Some("radar"))
        .expect("map image response")
        .expect("image present");
    assert_eq!((image.width, image.height), (1, 1));
    assert_eq!(image.rgba, vec![255, 0, 0, 255]);
    assert_eq!(
        codecs
            .item_names("seventh.items", Path::new("."), "items.dat", "ns")
            .expect("item names response"),
        Some(vec![("a".to_string(), "Alpha".to_string())])
    );
    assert_eq!(
        codecs
            .marker_positions("seventh.markers", Path::new("."))
            .expect("marker response"),
        Some(unnamed(&[[1.5, 2.5]]))
    );
    std::fs::remove_dir_all(&map_root).expect("remove map fixture");
    std::fs::remove_dir_all(&item_root).expect("remove item fixture");
    std::fs::remove_dir_all(&marker_root).expect("remove marker fixture");
}

/// One triangle, as a module leaves it in its memory for the host to read.
#[test]
fn the_shapes_of_a_map_come_out_of_the_memory_of_a_module()
{
    let corner = |x: f32, y: f32| return Corner { place: [x, y], color: [180, 170, 160] };
    let drawing = MapDrawing::flat(vec![corner(-50.0, 0.0), corner(50.0, 0.0), corner(0.0, 100.0)], vec![[0, 1, 2]]);
    let bytes = drawing.to_bytes();
    let stored: String = bytes.iter().map(|byte| return format!("\\{byte:02x}")).collect();
    let answer = format!(r#"{{"drawing":{{"ptr":2048,"len":{}}}}}"#, bytes.len());
    let module = decode_wat(&answer).replace(r#"(func (export "run")"#, &format!(r#"(data (i32.const 2048) "{stored}") (func (export "run")"#));
    let path = sandbox_fixture("shapes", &module);
    let root = path.parent().expect("fixture root").to_path_buf();
    let without = sandbox_fixture("no-shapes", &decode_wat(r#"{"drawing":null}"#));
    let without_root = without.parent().expect("fixture root").to_path_buf();
    let codecs = CodecSet { codecs: vec![codec("seventh.shapes", path), codec("seventh.none", without)] };
    assert_eq!(codecs.map_drawing("seventh.shapes", Path::new(".")).expect("the shapes"), Some(drawing));
    assert_eq!(codecs.map_drawing("seventh.none", Path::new(".")).expect("an answer"), None);
    std::fs::remove_dir_all(&root).expect("remove the fixture");
    std::fs::remove_dir_all(&without_root).expect("remove the fixture");
}

#[test]
fn a_codec_the_package_does_not_declare_is_named_with_the_operation()
{
    let mut spec = codec("seventh.save", PathBuf::from("codec.wasm"));
    spec.operations = vec![CodecOperation::DecryptSave];
    let codecs = CodecSet { codecs: vec![spec] };
    for (id, refused) in [
        ("seventh.save", codecs.encrypt_save("seventh.save", Path::new("."), b"plain").map(|_| return ())),
        ("eighth.save", codecs.decrypt_save("eighth.save", Path::new("."), b"save").map(|_| return ())),
        ("seventh.map", codecs.map_image("seventh.map", Path::new("."), None, None).map(|_| return ())),
    ]
    {
        let reason = refused.expect_err("nothing declares it").to_string();
        assert!(reason.contains(&format!("a codec `{id}` with the operation")), "{reason}");
    }
    // Only a cache asks for this one, and it works without.
    assert_eq!(codecs.source_identity("seventh.save", Path::new("."), None, None).ok(), Some(None));
}

/// The bundled packages have the rights of any other: their own codecs and
/// those of the packages they depend on.
#[test]
fn a_package_reaches_its_own_codecs_and_no_others()
{
    let packages = crate::package_store::platform_packages().expect("the bundled packages");
    for (package, own, foreign) in [
        ("gta-sa", "gta-sa.radar-tiles", "gta-v.map-tiles"),
        ("gta-v", "gta-v.map-tiles", "gta-sa.radar-tiles"),
        ("saints-row-2", "saints-row-2.peg-pc", "saints-row-3-saves.vbm-pc"),
        ("saints-row-3", "saints-row-3-saves.vbm-pc", "saints-row-2.peg-pc"),
    ]
    {
        let codecs = packages.codecs_of(package);
        let reaches = |id: &str| return codecs.find(id, CodecOperation::MapImage, Path::new(".")).is_some();
        assert!(reaches(own), "{package} reaches {own}");
        assert!(!reaches(foreign), "{package} does not reach {foreign}");
    }
}
