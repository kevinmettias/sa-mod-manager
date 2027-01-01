use super::{MAX_KEPT_BYTES, MAX_KEPT_MODULES, ModuleCache, compile};
use crate::{ModuleCall, PluginError, execute_wasm_module, invoke_plugin};
use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use wasmtime::Module;

struct Folder(PathBuf);

impl Folder
{
    fn new(name: &str) -> Self
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| return duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-compiled-modules-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create folder");
        return Self(root);
    }

    fn write(&self, wasm: &[u8]) -> PathBuf
    {
        let path = self.0.join("plugin.wasm");
        fs::write(&path, wasm).expect("write module");
        return path;
    }
}

impl Drop for Folder
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.0);
        return;
    }
}

/// A plugin that counts its calls in a global and in its memory and answers
/// `{"n":N}`, where N is `first` in the first call an instance gets and one more
/// in every later one. `body` runs before that.
fn counting_module(first: u8, body: &str) -> Vec<u8>
{
    return wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (global $calls (mut i32) (i32.const 48))
            (data (i32.const 0) "{{\"n\":{first}}}")
            (func (export "alloc") (param i32) (result i32) (i32.const 4096))
            (func $answer (result i64)
                (i32.store8 (i32.const 5)
                    (i32.add (i32.load8_u (i32.const 5)) (i32.sub (global.get $calls) (i32.const 48))))
                (global.set $calls (i32.add (global.get $calls) (i32.const 1)))
                (i64.const 7))
            (func (export "run") (param i32 i32) (result i64)
                {body}
                (call $answer)))"#
    ))
    .expect("module text");
}

/// The number the plugin at `path` answers with.
fn ask(path: &Path) -> Result<u64, PluginError>
{
    let response = invoke_plugin(
        "test.plugin",
        path,
        "1.0",
        Path::new("."),
        "readme_compatibility",
        &serde_json::json!({}),
    )?;
    return Ok(response.get("n").and_then(serde_json::Value::as_u64).expect("a number"));
}

/// Look `wasm` up and say whether it had to be compiled.
fn is_compiled(cache: &ModuleCache, wasm: &[u8]) -> bool
{
    let compiled = Cell::new(false);
    cache
        .module_of(wasm, |wasm| {
            compiled.set(true);
            return compile(wasm, "test");
        })
        .expect("module");
    return compiled.get();
}

fn is_same_compilation(left: &Module, right: &Module) -> bool
{
    return Module::same(left, right);
}

/// Asks a cache of its own: the tests that run beside this one could push the module out of the
/// program's cache between two of the lookups.
#[test]
fn a_module_is_compiled_once_for_the_same_bytes()
{
    let cache = ModuleCache::new(MAX_KEPT_MODULES, MAX_KEPT_BYTES);
    let module_in = |folder: &Folder| {
        let bytes = fs::read(folder.write(&counting_module(1, ""))).expect("read module");
        return cache.module_of(&bytes, |wasm| return compile(wasm, "test")).expect("module");
    };
    let folder = Folder::new("once");
    let first = module_in(&folder);
    assert!(is_same_compilation(&first, &module_in(&folder)));

    // Another file with the same bytes, as packages that share a module have.
    assert!(is_same_compilation(&first, &module_in(&Folder::new("once-other"))));
}

#[test]
fn a_rewritten_module_answers_even_with_the_same_size_and_time()
{
    let folder = Folder::new("rewrite");
    let old = counting_module(1, "");
    let new = counting_module(2, "");
    assert_eq!(old.len(), new.len());
    let path = folder.write(&old);
    let written = fs::metadata(&path).expect("metadata").modified().expect("time");
    assert_eq!(ask(&path).expect("answer"), 1);

    folder.write(&new);
    let file = fs::File::options().write(true).open(&path).expect("open");
    file.set_modified(written).expect("set time");
    drop(file);
    let rewritten = fs::metadata(&path).expect("metadata");
    assert_eq!(rewritten.modified().expect("time"), written);
    assert_eq!(rewritten.len(), u64::try_from(old.len()).expect("length"));
    assert_eq!(ask(&path).expect("answer"), 2);

    folder.write(&old);
    assert_eq!(ask(&path).expect("answer"), 1);
}

#[test]
fn a_module_that_became_broken_or_disappeared_is_refused()
{
    let folder = Folder::new("broken");
    let path = folder.write(&counting_module(3, ""));
    assert_eq!(ask(&path).expect("answer"), 3);

    folder.write(b"not a module");
    for _ in 0..2
    {
        let error = ask(&path).expect_err("a broken module is refused").to_string();
        assert!(error.contains("module failed validation"), "{error}");
    }
    fs::remove_file(&path).expect("remove module");
    let error = ask(&path).expect_err("a missing module is refused").to_string();
    assert!(error.contains("cannot read module"), "{error}");
}

#[test]
fn every_call_starts_with_fresh_memory_and_globals()
{
    let folder = Folder::new("fresh");
    let path = folder.write(&counting_module(4, ""));
    for _ in 0..3
    {
        assert_eq!(ask(&path).expect("answer"), 4);
    }
}

#[test]
fn a_call_that_trapped_leaves_nothing_behind()
{
    let folder = Folder::new("trap");
    // Gives up on a long request, after changing what the answer is made of.
    let trap = "(if (i32.gt_u (local.get 1) (i32.const 200)) (then (drop (call $answer)) (unreachable)))";
    let path = folder.write(&counting_module(5, trap));
    for _ in 0..2
    {
        assert_eq!(ask(&path).expect("answer"), 5);
        let error = invoke_plugin(
            "test.plugin",
            &path,
            "1.0",
            Path::new("."),
            "readme_compatibility",
            &serde_json::json!({ "padding": "x".repeat(400) }),
        )
        .expect_err("a trap is reported")
        .to_string();
        assert!(error.contains("plugin `test.plugin`") && error.contains("execution failed"), "{error}");
    }
}

#[test]
fn a_kept_module_costs_a_call_the_same_fuel_as_a_new_one()
{
    let wasm = counting_module(6, "");
    let module = compile(&wasm, "test").expect("module");
    let spent = |module: &Module| {
        let mut store = wasmtime::Store::new(module.engine(), ());
        store.set_fuel(1_000_000).expect("fuel");
        let instance = wasmtime::Linker::new(module.engine())
            .instantiate(&mut store, module)
            .expect("instance");
        instance
            .get_typed_func::<(i32, i32), i64>(&mut store, "run")
            .expect("export")
            .call(&mut store, (0, 0))
            .expect("call");
        return store.get_fuel().expect("fuel");
    };
    let first = spent(&module);
    assert!(first < 1_000_000);
    assert_eq!(spent(&module), first);
}

#[test]
fn the_module_unused_for_the_longest_time_makes_room()
{
    let cache = ModuleCache::new(2, usize::MAX);
    let [one, two, three] = [1, 2, 3].map(|first| return counting_module(first, ""));
    assert!(is_compiled(&cache, &one));
    assert!(is_compiled(&cache, &two));
    assert!(!is_compiled(&cache, &one));
    assert!(is_compiled(&cache, &three));
    assert!(!is_compiled(&cache, &one));
    assert!(is_compiled(&cache, &two));
    assert_eq!(cache.lock().len(), 2);
}

#[test]
fn kept_modules_stay_within_their_bytes()
{
    let one = counting_module(1, "");
    let two = counting_module(2, "");
    let room_for_one = ModuleCache::new(MAX_KEPT_MODULES, one.len());
    assert!(is_compiled(&room_for_one, &one));
    assert!(!is_compiled(&room_for_one, &one));
    assert!(is_compiled(&room_for_one, &two));
    assert_eq!(room_for_one.lock().len(), 1);

    let no_room = ModuleCache::new(MAX_KEPT_MODULES, 1);
    assert!(is_compiled(&no_room, &one));
    assert!(is_compiled(&no_room, &one));
    assert_eq!(no_room.lock().len(), 0);
}

/// Prints what one call to a shipped module costs with and without the cache.
/// Run it in release, on a quiet machine:
/// `cargo test --release -p sa-mod-manager-plugin-host -- --ignored --nocapture cost_of_a_call`
#[test]
#[ignore = "a measurement, not a check"]
fn cost_of_a_call()
{
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/gta-sa/domain.wasm");
    let report = |what: &str, calls: u32, work: &mut dyn FnMut()| {
        let mut times: Vec<Duration> = (0..calls)
            .map(|_| {
                let start = Instant::now();
                work();
                return start.elapsed();
            })
            .collect();
        times.sort_unstable();
        let mean = times.iter().sum::<Duration>().checked_div(calls).unwrap_or_default();
        let middle = times.get(times.len() / 2).copied().unwrap_or_default();
        println!("{what}: mean {mean:?}, median {middle:?}, {calls} calls");
        return;
    };
    let input = r#"{"operation":"readme_compatibility","text":""}"#;
    let call = || {
        return ModuleCall {
            label: "timing",
            operation: "readme_compatibility",
            folder: crate::ReadableFolder::plain(Path::new(".")),
            input,
            surveys: None,
        };
    };
    let uncached = || return compile(&fs::read(&path).expect("read"), "timing");
    let cache = ModuleCache::new(MAX_KEPT_MODULES, MAX_KEPT_BYTES);
    let cached = || {
        return cache.module_of(&fs::read(&path).expect("read"), |wasm| return compile(wasm, "timing"));
    };
    let warm = cached().expect("module");
    println!("{}: {} bytes", path.display(), fs::metadata(&path).expect("metadata").len());
    report("read the file", 200, &mut || {
        let _ = std::hint::black_box(fs::read(&path).expect("read"));
        return;
    });
    report("read and find it kept", 200, &mut || {
        let _ = std::hint::black_box(cached().expect("module"));
        return;
    });
    report("run a kept module", 200, &mut || {
        let _ = execute_wasm_module(|| return Ok(warm.clone()), call()).expect("call");
        return;
    });
    report("call, compiled every time", 50, &mut || {
        let _ = execute_wasm_module(uncached, call()).expect("call");
        return;
    });
    report("call, with the cache", 1000, &mut || {
        let _ = execute_wasm_module(cached, call()).expect("call");
        return;
    });
}
