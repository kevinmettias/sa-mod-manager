//! `update providers`: the update providers and the lifecycle capabilities they offer.

use super::{AppError, usage_error, provider_descriptors, print_json_report};

/// List the update providers and the capabilities the package lifecycle can
/// rely on (direct download, credentials, conditional GET).
pub(in crate::cli) fn handle_update_providers_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other =>
            {
                return Err(usage_error(&format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let providers = provider_descriptors();
    if json
    {
        print_json_report(&providers)?;
        return Ok(());
    }
    for provider in providers
    {
        println!(
            "{:<8} {:<20} direct_download={} credential={} conditional_get={}",
            provider.kind,
            provider.display,
            provider.direct_download,
            provider.requires_credential,
            provider.conditional_get
        );
        println!("         {}", provider.notes);
    }
    return Ok(());
}
