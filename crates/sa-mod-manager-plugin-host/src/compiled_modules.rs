//! Compiled plugin modules, kept between calls.
//!
//! Compiling a module costs far more than calling it, and one operation can
//! ask a plugin about thousands of files. A compiled [`Module`] is immutable
//! code: every call still gets its own store, memory, fuel and file access, so
//! nothing one call does reaches the next.
//!
//! A module is found again by the SHA-256 of its bytes, which are read for
//! every call. A changed file is therefore never answered by the module it held
//! before, whatever its size and times say, and packages that ship the same
//! module share one compilation. The digest is a complete key because every
//! module is compiled with the one configuration in [`compile`]; what differs
//! between operations (fuel and memory) belongs to a call's store.

use crate::{MAX_MODULE_BYTES, PluginError, module_error};
use sha2::{Digest as _, Sha256};
use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use wasmi::{Config, CustomFuelCosts, Engine, Module};

/// Room for the modules of a large package set.
const MAX_KEPT_MODULES: usize = 16;
/// Room for two modules of the largest size a package may ship. A compiled
/// module takes a small multiple of its file.
const MAX_KEPT_BYTES: usize = 64 * 1024 * 1024;

static KEPT: ModuleCache = ModuleCache::new(MAX_KEPT_MODULES, MAX_KEPT_BYTES);

type ModuleDigest = [u8; 32];

struct KeptModule
{
    digest: ModuleDigest,
    /// Size of the module file.
    bytes: usize,
    module: Module,
}

struct ModuleCache
{
    /// The one unused for the longest time first. The lock is held to look a
    /// module up or to store one, never while one is read, compiled or run.
    modules: Mutex<VecDeque<KeptModule>>,
    max_modules: usize,
    max_bytes: usize,
}

impl ModuleCache
{
    const fn new(max_modules: usize, max_bytes: usize) -> Self
    {
        return Self { modules: Mutex::new(VecDeque::new()), max_modules, max_bytes };
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<KeptModule>>
    {
        return self.modules.lock().unwrap_or_else(PoisonError::into_inner);
    }

    /// The kept module compiled from exactly these bytes, otherwise what
    /// `compile` makes of them. A module that does not compile is not kept.
    fn module_of(
        &self,
        wasm: &[u8],
        compile: impl FnOnce(&[u8]) -> Result<Module, PluginError>,
    ) -> Result<Module, PluginError>
    {
        let digest: ModuleDigest = Sha256::digest(wasm).into();
        if let Some(module) = self.find(&digest)
        {
            return Ok(module);
        }
        let module = compile(wasm)?;
        self.keep(KeptModule { digest, bytes: wasm.len(), module: module.clone() });
        return Ok(module);
    }

    fn find(&self, digest: &ModuleDigest) -> Option<Module>
    {
        let mut modules = self.lock();
        let place = modules.iter().position(|kept| return kept.digest == *digest)?;
        let kept = modules.remove(place)?;
        let module = kept.module.clone();
        modules.push_back(kept);
        return Some(module);
    }

    fn keep(&self, new: KeptModule)
    {
        let mut modules = self.lock();
        // Another call may have compiled the same bytes meanwhile.
        modules.retain(|kept| return kept.digest != new.digest);
        modules.push_back(new);
        while modules.len() > self.max_modules
            || modules.iter().map(|kept| return kept.bytes).sum::<usize>() > self.max_bytes
        {
            modules.pop_front();
        }
        return;
    }
}

/// The compiled module of a file as it is now.
pub(crate) fn module_at(module_path: &Path, label: &str) -> Result<Module, PluginError>
{
    let cannot_read = |err: std::io::Error| {
        return module_error(label, format!("cannot read module {}: {err}", module_path.display()));
    };
    let metadata = fs::metadata(module_path).map_err(cannot_read)?;
    if metadata.len() > MAX_MODULE_BYTES
    {
        return Err(module_error(label, "module file is too large"));
    }
    return module_of(&fs::read(module_path).map_err(cannot_read)?, label);
}

/// The compiled module of these bytes.
pub(crate) fn module_of(wasm: &[u8], label: &str) -> Result<Module, PluginError>
{
    return KEPT.module_of(wasm, |wasm| return compile(wasm, label));
}

/// Validate and compile module bytes with the sandbox's restrictions.
///
/// Functions are translated when they are first called. By default that work is
/// charged to the call that happens to need it, so with a kept module the same
/// request would cost the first call more fuel than the next. It is not charged
/// here: every call has all its fuel for running the module, and translation
/// stays bounded because it happens once per function of a module whose size is
/// limited.
fn compile(wasm: &[u8], label: &str) -> Result<Module, PluginError>
{
    let mut config = Config::default();
    config.consume_fuel(true);
    config.fuel_cost(CustomFuelCosts {
        // wasmi's own cost
        bytes_copied_per_fuel: 64,
        fuel_per_bytes_translated: 0,
        fuel_per_bytes_validated: 0,
    });
    config.wasm_multi_memory(false);
    config.wasm_tail_call(false);
    config.wasm_extended_const(false);
    return Module::new(&Engine::new(&config), wasm)
        .map_err(|err| return module_error(label, format!("module failed validation: {err}")));
}

#[cfg(test)]
mod tests;
