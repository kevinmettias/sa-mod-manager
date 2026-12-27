//! Host operation names an executable package plugin can declare and the host invokes.
//! One typed vocabulary keeps package validation and host dispatch from drifting.

use crate::prelude::*;
pub use sa_mod_manager_plugin_contract::PluginOperation;
pub(crate) use sa_mod_manager_plugin_contract::OperationOwner;

/// Invoke an operation no game owns (`OperationOwner::Tool`). When several
/// packages ship it, the game `install_root` lies in answers with its own.
pub fn invoke_package_plugin(
    operation: PluginOperation,
    payload: &serde_json::Value,
    install_root: &std::path::Path,
) -> Result<serde_json::Value, AppError>
{
    let Some(plugin) =
        crate::resolve_tool_plugin(Some(install_root), operation)?
    else
    {
        return Err(AppError::Usage(format!(
            "no loaded package enables the `{}` plugin",
            operation.id()
        )));
    };
    return crate::adapter_codecs::CodecSet::invoke_plugin(
        &plugin,
        install_root,
        operation.id(),
        payload,
    );
}

#[cfg(test)]
mod tests;
