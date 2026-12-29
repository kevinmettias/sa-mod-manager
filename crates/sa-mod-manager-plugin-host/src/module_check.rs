//! Whether the sandbox can run a module, found out without running it.

use crate::{compiled_modules, host_calls};
use sa_mod_manager_plugin_contract::{host_files, module_exports};
use std::path::Path;
use wasmtime::{ExternType, FuncType, Module, ValType};

/// Everything that keeps the sandbox from running the module at `path`: a file
/// it cannot load, a function it calls and does not find, and a function the
/// module calls that the sandbox does not offer.
#[must_use]
pub fn check_module(path: &Path) -> Vec<String>
{
    let module = match compiled_modules::module_at(path, "the module")
    {
        Ok(module) => module,
        Err(reason) => return vec![reason.to_string()],
    };
    let mut problems = missing_exports(&module);
    problems.extend(foreign_imports(&module));
    return problems;
}

fn missing_exports(module: &Module) -> Vec<String>
{
    let mut problems = Vec::new();
    if !matches!(module.get_export(module_exports::MEMORY), Some(ExternType::Memory(_)))
    {
        problems.push(format!("the module does not export its memory as `{}`", module_exports::MEMORY));
    }
    for (name, signature) in [
        (module_exports::ALLOCATE, FuncType::new(module.engine(), [ValType::I32], [ValType::I32])),
        (module_exports::RUN, FuncType::new(module.engine(), [ValType::I32, ValType::I32], [ValType::I64])),
    ]
    {
        match module.get_export(name)
        {
            Some(ExternType::Func(function)) if FuncType::eq(&function, &signature) => {}
            Some(ExternType::Func(_)) => problems.push(format!(
                "the module's function `{name}` does not take and return what the contract says"
            )),
            _ => problems.push(format!("the module does not export the function `{name}`")),
        }
    }
    return problems;
}

/// The imports the sandbox has nothing for.
fn foreign_imports(module: &Module) -> Vec<String>
{
    let offered = host_calls::offered(module.engine());
    return module
        .imports()
        .filter(|import| {
            let ExternType::Func(wanted) = import.ty() else
            {
                return true;
            };
            return import.module() != host_files::MODULE
                || !offered.iter().any(|(name, signature)| return *name == import.name() && FuncType::eq(signature, &wanted));
        })
        .map(|import| {
            return format!(
                "the module needs `{}.{}`, which the sandbox does not offer in that form",
                import.module(),
                import.name()
            );
        })
        .collect();
}

#[cfg(test)]
mod tests;
