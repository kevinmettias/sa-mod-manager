use super::decode_response;
use crate::limits::OperationLimits;
use crate::{Codec, MapImage, PluginError};
use std::path::PathBuf;

/// A module that answers every request with `response`, after `body` ran, and
/// holds eight pixel bytes `01 02 .. 08` at address 2048.
fn answering_module(response: &str, body: &str) -> String
{
    return format!(
        r#"(module
            (memory (export "memory") 1)
            (data (i32.const 0) "{}")
            (data (i32.const 2048) "\01\02\03\04\05\06\07\08")
            (func (export "alloc") (param i32) (result i32) (i32.const 4096))
            (func (export "run") (param i32 i32) (result i64)
                {body}
                (i64.const {})))"#,
        response.replace('"', "\\\""),
        response.len()
    );
}

struct Fixture
{
    root: PathBuf,
    module: PathBuf,
}

impl Fixture
{
    fn new(name: &str, module: &str) -> Self
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-map-image-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture folder");
        let module_path = root.join("codec.wasm");
        std::fs::write(&module_path, wat::parse_str(module).expect("compile fixture module"))
            .expect("write fixture module");
        return Self {
            root,
            module: module_path,
        };
    }

    fn codec(&self) -> Codec<'_>
    {
        return Codec { id: "seventh.map", module: &self.module, contract: "1.0", install_root: &self.root, kept_in: None };
    }

    fn map_image(&self) -> Result<Option<MapImage>, PluginError>
    {
        return self.codec().map_image(None, None);
    }
}

impl Drop for Fixture
{
    fn drop(&mut self)
    {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn pixels_are_copied_out_of_the_module_memory()
{
    let fixture = Fixture::new(
        "pointer",
        &answering_module(
            r#"{"image":{"width":2,"height":1,"rgba_ptr":2048,"rgba_len":8}}"#,
            "",
        ),
    );
    let image = fixture.map_image().expect("module runs").expect("image present");
    assert_eq!((image.width, image.height), (2, 1));
    assert_eq!(image.rgba, vec![1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn the_hex_form_and_an_absent_image_stay_accepted()
{
    let hex = decode_response(
        r#"{"image":{"width":1,"height":1,"rgba_hex":"ff0000ff"}}"#,
        None,
    )
    .expect("hex form decodes")
    .expect("image present");
    assert_eq!(hex.rgba, vec![255, 0, 0, 255]);
    assert_eq!(decode_response(r#"{"image":null}"#, None), Ok(None));
}

#[test]
fn a_pixel_range_that_does_not_fit_the_module_memory_is_refused()
{
    // One 64 KiB page: the last address that still holds eight bytes is 65528.
    for (ptr, len, reason) in [
        ("65529", "8", "lies outside"),
        ("4294967295", "8", "lies outside"),
        ("2048", "7", "expected 8"),
        ("2048", "4294967295", "expected 8"),
        ("-1", "8", "invalid"),
        ("2048", "-8", "invalid"),
    ]
    {
        let response =
            format!(r#"{{"image":{{"width":2,"height":1,"rgba_ptr":{ptr},"rgba_len":{len}}}}}"#);
        let fixture = Fixture::new("range", &answering_module(&response, ""));
        let error = fixture
            .map_image()
            .expect_err("a bad pixel range is refused")
            .to_string();
        assert!(error.contains("codec `seventh.map` sandbox"), "{error}");
        assert!(error.contains(reason), "ptr {ptr} len {len}: {error}");
    }
}

#[test]
fn an_image_must_say_where_its_pixels_are_exactly_once()
{
    let memory = [0u8; 16];
    for fields in [
        r#""rgba_ptr":0"#,
        r#""rgba_len":4"#,
        r#""rgba_ptr":0,"rgba_len":4,"rgba_hex":"00000000""#,
        r#""name":"none""#,
    ]
    {
        let response = format!(r#"{{"image":{{"width":1,"height":1,{fields}}}}}"#);
        let error = decode_response(&response, Some(&memory)).expect_err("ambiguous pixels");
        assert!(error.contains("rgba_ptr"), "{fields}: {error}");
    }
    let error = decode_response(
        r#"{"image":{"width":1,"height":1,"rgba_ptr":0,"rgba_len":4}}"#,
        None,
    )
    .expect_err("a host-side answer has no module memory");
    assert!(error.contains("sandboxed module"), "{error}");
}

#[test]
fn an_image_over_the_supported_size_is_refused_before_it_is_read()
{
    let error = decode_response(
        r#"{"image":{"width":8193,"height":8192,"rgba_ptr":0,"rgba_len":4}}"#,
        Some(&[0u8; 16]),
    )
    .expect_err("oversized image");
    assert!(error.contains("8193x8192") && error.contains("256 MB"), "{error}");
    let error = decode_response(
        r#"{"image":{"width":4294967295,"height":4294967295,"rgba_hex":""}}"#,
        None,
    )
    .expect_err("overflowing image");
    assert!(error.contains("image"), "{error}");
}

/// Grow the module memory by `pages` 64 KiB pages and trap when that fails.
fn growing_module(pages: u32) -> String
{
    return answering_module(
        r#"{"image":null,"identity":"grown"}"#,
        &format!(
            "(if (i32.eq (memory.grow (i32.const {pages})) (i32.const -1)) (then (unreachable)))"
        ),
    );
}

#[test]
fn a_refused_memory_request_is_reported_with_its_size_and_limit()
{
    // 1024 pages more than the first one is one page over 64 MB.
    let fixture = Fixture::new("grow", &growing_module(1024));
    let error = fixture.codec().source_identity(None, None)
        .expect_err("65 MB is over the standard limit")
        .to_string();
    assert!(
        error.contains("needed 65 MB") && error.contains("may use 64 MB"),
        "{error}"
    );
    assert_eq!(
        fixture.map_image().expect("map_image may use more memory"),
        None
    );

    let limit = OperationLimits::for_operation("map_image").memory_bytes;
    let pages = u32::try_from(limit.div_ceil(65536)).expect("page count fits");
    let fixture = Fixture::new("grow-map", &growing_module(pages));
    let error = fixture
        .map_image()
        .expect_err("map_image memory is bounded too")
        .to_string();
    assert!(error.contains("`map_image` may use 384 MB"), "{error}");
}

#[test]
fn a_trapped_module_can_say_why_it_gave_up()
{
    let module = |message: &str, len: usize| {
        return format!(
            r#"(module
                (memory (export "memory") 1)
                (data (i32.const 64) "{message}")
                (func (export "alloc") (param i32) (result i32) (i32.const 4096))
                (func (export "failure") (result i64)
                    (i64.or (i64.shl (i64.const 64) (i64.const 32)) (i64.const {len})))
                (func (export "run") (param i32 i32) (result i64) (unreachable)))"#
        );
    };
    let fixture = Fixture::new("failure", &module("no such\\0atexture", 15));
    let error = fixture.map_image().expect_err("module gave up").to_string();
    assert_eq!(
        error,
        "codec `seventh.map` sandbox: execution failed: no such texture"
    );
    let long = "x".repeat(20_000);
    let fixture = Fixture::new("failure-long", &module(&long, long.len()));
    let error = fixture.map_image().expect_err("module gave up").to_string();
    assert!(
        error.contains("xxx") && error.len() < 4200,
        "a long message is cut: {} bytes",
        error.len()
    );
    let silent = Fixture::new(
        "failure-none",
        &answering_module(r#"{"image":null}"#, "(unreachable)"),
    );
    let error = silent.map_image().expect_err("module trapped").to_string();
    assert!(error.contains("unreachable"), "{error}");
}

#[test]
fn only_map_texture_operations_get_larger_limits()
{
    let standard = OperationLimits::for_operation("item_names");
    let icons = OperationLimits::for_operation("map_icons");
    assert!(icons.fuel > standard.fuel && icons.memory_bytes == 128 * 1024 * 1024);
    assert_eq!(standard, OperationLimits::for_operation("save_codec"));
    assert_eq!(standard.memory_bytes, 64 * 1024 * 1024);
    let identity = OperationLimits::for_operation("source_identity");
    assert_eq!(identity.memory_bytes, standard.memory_bytes);
    assert!(identity.fuel > standard.fuel);
}
