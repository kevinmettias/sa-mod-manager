//! Running a package's plugin modules in a sandbox.
//!
//! What a module is and what it is asked is described in
//! `sa_mod_manager_plugin_contract`; this crate is the side that runs it.
//!
//! The host checks that every path a module reads stays inside the folder opened
//! for it, and offers nothing that writes, starts a process or reaches the
//! network. An execution has a fuel and a memory limit; `map_image`,
//! `map_icons` and `source_identity` get larger ones because they read whole
//! textures (`limits`).

use sa_mod_manager_plugin_contract::{
    MAX_FAILURE_BYTES, MAX_MODULE_BYTES, MODULE_CONTRACT, module_exports, request, unpack_range,
};
use std::path::Path;
use std::sync::Arc;
use wasmtime::{Instance, Linker, Memory, Module, Store, Trap, TypedFunc};

mod codec;
mod compiled_modules;
mod host_calls;
mod kept_answers;
mod limits;
mod looks;
mod map_drawing;
mod memory_place;
mod world_scene;
mod map_icons;
mod map_image;
mod module_check;
mod open_folder;
mod pixel_runs;

pub use host_calls::forget_unpacked;
pub use codec::{Codec, MapImage, MarkerPosition, NamedArea, Road, RoadKind};
pub use sa_mod_manager_map_drawing::MapDrawing;
pub use sa_mod_manager_world_scene::{PackedTexture, Shape, World};
pub use module_check::check_module;
pub use open_folder::{LaidOver, ReadableFolder};

use limits::{MAX_MEMORY_BYTES, OperationLimits, SandboxLimiter, megabytes};
use open_folder::OpenFolder;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginError
{
    Usage(String),
}

impl std::fmt::Display for PluginError
{
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        return match self
        {
            PluginError::Usage(message) => formatter.write_str(message),
        };
    }
}

impl std::error::Error for PluginError {}
/// Adds a user-readable reason to a plugin sandbox failure.
impl PluginError
{
    pub fn usage(message: impl Into<String>) -> Self
    {
        return Self::Usage(message.into());
    }
}

/// Host stack given to one sandboxed module execution: the calls of a module run on it, up to
/// the limit of the engine, and so does the compiler.
const WASM_SANDBOX_STACK_BYTES: usize = 8 * 1024 * 1024;
/// Fuel for the `failure` export after a module trapped.
const FAILURE_FUEL: u64 = 10_000_000;

/// What a module found in each of a game's files, in words of its own, for the answer that it
/// puts together from all of them.
type Surveys = Arc<Vec<Vec<u8>>>;

struct SandboxHost
{
    folder: OpenFolder,
    surveys: Surveys,
    limiter: SandboxLimiter,
}

/// A finished module call: its JSON answer, and the module memory the answer
/// may point into.
struct ModuleRun
{
    text: String,
    store: Store<SandboxHost>,
    memory: Memory,
}

impl ModuleRun
{
    fn memory(&self) -> &[u8]
    {
        return self.memory.data(&self.store);
    }

    /// What the module looked at to answer.
    fn looks(&self) -> looks::Looks
    {
        return self.store.data().folder.looks.borrow().clone();
    }
}

/// One module call: which module this is in messages, the operation, and the
/// JSON request.
#[derive(Clone, Copy)]
struct ModuleCall<'a>
{
    label: &'a str,
    operation: &'a str,
    folder: ReadableFolder<'a>,
    input: &'a str,
    surveys: Option<&'a Surveys>,
}

fn module_error(label: &str, message: impl std::fmt::Display) -> PluginError
{
    return PluginError::Usage(format!("{label} sandbox: {message}"));
}

/// Ask a package's plugin to answer `operation` for the game at `install_root`.
///
/// # Errors
///
/// When the module cannot run, or answers with something that is not JSON.
pub fn invoke_plugin(
    plugin_id: &str,
    module_path: &Path,
    contract: &str,
    install_root: &Path,
    operation: &str,
    payload: &serde_json::Value,
) -> Result<serde_json::Value, PluginError>
{
    return invoke_plugin_in(plugin_id, module_path, contract, ReadableFolder::plain(install_root), operation, payload);
}

/// The same about a folder that has files laid over it.
///
/// # Errors
///
/// When the module cannot run, or answers with something that is not JSON.
pub fn invoke_plugin_in(
    plugin_id: &str,
    module_path: &Path,
    contract: &str,
    folder: ReadableFolder<'_>,
    operation: &str,
    payload: &serde_json::Value,
) -> Result<serde_json::Value, PluginError>
{
    let mut object = payload.as_object().cloned().unwrap_or_default();
    // After the payload, so no field of it can stand in for these.
    for (key, value) in [
        (request::CONTRACT, MODULE_CONTRACT.to_string()),
        (request::PLUGIN_ID, plugin_id.to_string()),
        (request::OPERATION, operation.to_string()),
    ]
    {
        object.insert(key.to_string(), serde_json::Value::String(value));
    }
    let input = serde_json::to_string(&serde_json::Value::Object(object)).map_err(|err| {
        module_error(&format!("plugin `{plugin_id}`"), format!("cannot encode request: {err}"))
    })?;
    let label = format!("plugin `{plugin_id}`");
    let run = execute_module(
        module_path,
        contract,
        ModuleCall {
            label: &label,
            operation,
            folder,
            input: &input,
            surveys: None,
        },
    )?;
    return serde_json::from_str(&run.text)
        .map_err(|err| module_error(&label, format!("returned invalid JSON: {err}")));
}

fn execute_module(
    module_path: &Path,
    contract: &str,
    call: ModuleCall<'_>,
) -> Result<ModuleRun, PluginError>
{
    let label = call.label;
    MODULE_CONTRACT.check(contract).map_err(|reason| return module_error(label, reason))?;
    return execute_wasm_module(|| return compiled_modules::module_at(module_path, label), call);
}

/// Run a module on a worker whose stack fits the sandbox; `load` gives the
/// compiled module there, because compiling may need that stack too.
fn execute_wasm_module(
    load: impl FnOnce() -> Result<Module, PluginError> + Send,
    call: ModuleCall<'_>,
) -> Result<ModuleRun, PluginError>
{
    let label = call.label;
    return std::thread::scope(|scope| {
        let handle = std::thread::Builder::new()
            .name("wasm-sandbox".to_string())
            .stack_size(WASM_SANDBOX_STACK_BYTES)
            .spawn_scoped(scope, || {
                return execute_wasm_module_on_stack(&load()?, call);
            })
            .map_err(|err| module_error(label, format!("cannot start sandbox worker: {err}")))?;
        return match handle.join()
        {
            Ok(result) => result,
            Err(_) => Err(module_error(label, "sandbox worker panicked")),
        };
    });
}

/// Where a module says its text is.
fn place(packed: i64) -> Option<(usize, usize)>
{
    let (start, len) = unpack_range(packed);
    return Some((usize::try_from(start).ok()?, usize::try_from(len).ok()?));
}

/// The reason a trapped module recorded through its optional `failure` export.
fn module_failure(
    store: &mut Store<SandboxHost>,
    instance: &Instance,
    memory: Memory,
) -> Option<String>
{
    let failure: TypedFunc<(), i64> = instance.get_typed_func(&mut *store, module_exports::FAILURE).ok()?;
    store.set_fuel(FAILURE_FUEL).ok()?;
    let packed = failure.call(&mut *store, ()).ok()?;
    let (start, len) = place(packed)?;
    let end = start.checked_add(len.min(MAX_FAILURE_BYTES))?;
    let text = String::from_utf8_lossy(memory.data(&*store).get(start..end)?)
        .replace(char::is_control, " ");
    let text = text.trim();
    if text.is_empty()
    {
        return None;
    }
    return Some(text.to_string());
}

/// Say why a module call trapped: a refused memory request, the reason the
/// module gave, or the trap itself.
fn trap_reason(
    store: &mut Store<SandboxHost>,
    instance: &Instance,
    memory: Memory,
    operation: &str,
    error: &wasmtime::Error,
) -> String
{
    let limits = OperationLimits::for_operation(operation);
    let mut reasons = Vec::new();
    if let Some(needed) = store.data().limiter.refused_memory_bytes()
    {
        reasons.push(format!(
            "the module needed {} MB of memory; `{operation}` may use {} MB",
            megabytes(needed),
            megabytes(limits.memory_bytes)
        ));
    }
    if error.downcast_ref::<Trap>() == Some(&Trap::OutOfFuel)
    {
        reasons.push(format!(
            "the module did more work than `{operation}` allows ({} fuel)",
            limits.fuel
        ));
    }
    if let Some(reason) = module_failure(store, instance, memory)
    {
        reasons.push(reason);
    }
    if reasons.is_empty()
    {
        reasons.push(format!("the module stopped in its sandbox and gave no reason ({})", error.root_cause()));
    }
    return reasons.join("; ");
}

fn execute_wasm_module_on_stack(
    module: &Module,
    call: ModuleCall<'_>,
) -> Result<ModuleRun, PluginError>
{
    let ModuleCall { label, operation, folder, input, surveys } = call;
    let limits = OperationLimits::for_operation(operation);
    let mut store = Store::new(
        module.engine(),
        SandboxHost {
            folder: folder.opened(),
            surveys: surveys.cloned().unwrap_or_default(),
            limiter: SandboxLimiter::new(limits),
        },
    );
    store.limiter(|host| &mut host.limiter);
    store
        .set_fuel(limits.fuel)
        .map_err(|err| module_error(label, format!("cannot configure sandbox fuel: {err}")))?;
    let mut linker = Linker::new(module.engine());
    host_calls::define(&mut linker).map_err(|reason| return module_error(label, reason))?;
    let instance = linker
        .instantiate(&mut store, module)
        .map_err(|err| module_error(label, format!("instantiation failed: {err}")))?;
    let input_len = i32::try_from(input.len())
        .map_err(|_| module_error(label, "request is too large"))?;
    let alloc: TypedFunc<i32, i32> = instance
        .get_typed_func(&mut store, module_exports::ALLOCATE)
        .map_err(|err| module_error(label, format!("module has no `alloc` export: {err}")))?;
    let memory = instance
        .get_memory(&mut store, module_exports::MEMORY)
        .ok_or_else(|| module_error(label, "module has no `memory` export"))?;
    let input_ptr = alloc.call(&mut store, input_len).map_err(|err| {
        let reason = trap_reason(&mut store, &instance, memory, operation, &err);
        return module_error(label, format!("`alloc` failed: {reason}"));
    })?;
    let input_start = usize::try_from(input_ptr)
        .map_err(|_| module_error(label, "`alloc` returned a negative pointer"))?;
    let input_end = input_start
        .checked_add(input.len())
        .ok_or_else(|| module_error(label, "`alloc` returned an overflowing pointer"))?;
    if memory.data(&store).len() > limits.memory_bytes
    {
        return Err(module_error(label, "module memory exceeds the sandbox limit"));
    }
    let Some(target) = memory.data_mut(&mut store).get_mut(input_start..input_end) else
    {
        return Err(module_error(label, "`alloc` returned a buffer outside memory"));
    };
    target.copy_from_slice(input.as_bytes());
    let run: TypedFunc<(i32, i32), i64> = instance
        .get_typed_func(&mut store, module_exports::RUN)
        .map_err(|err| module_error(label, format!("module has no `run` export: {err}")))?;
    let packed = run.call(&mut store, (input_ptr, input_len)).map_err(|err| {
        let reason = trap_reason(&mut store, &instance, memory, operation, &err);
        return module_error(label, format!("execution failed: {reason}"));
    })?;
    let (output_start, output_len) = place(packed)
        .ok_or_else(|| module_error(label, "`run` returned an invalid result range"))?;
    if output_len > MAX_MEMORY_BYTES
    {
        return Err(module_error(label, "`run` returned an oversized result"));
    }
    let output_end = output_start
        .checked_add(output_len)
        .ok_or_else(|| module_error(label, "`run` returned an overflowing result"))?;
    let output = {
        let Some(slice) = memory.data(&store).get(output_start..output_end) else
        {
            return Err(module_error(label, "`run` returned a result outside memory"));
        };
        slice.to_vec()
    };
    let text = String::from_utf8(output)
        .map_err(|_| module_error(label, "`run` returned non-UTF-8 JSON"))?;
    return Ok(ModuleRun { text, store, memory });
}
