//! `update auth status|set|clear`: the Nexus API key in the credential store.

use super::{log_warn, AppError, nexus_api_key, io, set_nexus_api_key, usage_error, clear_nexus_api_key};

/// `update auth status|set|clear` manages the Nexus API key. The key value is
/// read from stdin for `set` and is never printed, logged, or echoed back.
/// Report whether a Nexus API key is stored and where it came from.
pub(in crate::cli) fn report_auth_status(json: bool) -> Result<(), AppError>
{
    let secret = nexus_api_key();
    let key = secret.value;
    let source = secret.source;
    let configured = key.is_some();
    if source == "environment"
    {
        log_warn!(
            "the Nexus API key comes from the environment; prefer `update auth set` so it lives in Windows Credential Manager"
        );
    }
    if json
    {
        println!(
            "{}",
            serde_json::json!({
                "configured": configured,
                "source": source,
            })
        );
    }
    else if configured
    {
        println!("Nexus API key: configured ({source})");
    }
    else
    {
        println!(
            "Nexus API key: not configured; run `update auth set` and paste the key on stdin"
        );
    }
    return Ok(());

}

/// Read a Nexus API key from stdin and store it in the credential store.
pub(in crate::cli) fn store_auth_key(json: bool) -> Result<(), AppError>
{
    let key = io::read_to_string(io::stdin())
        .map_err(|err| AppError::Tool(format!("could not read the key from stdin: {err}")))?;
    set_nexus_api_key(&key)?;
    if json
    {
        println!("{}", serde_json::json!({ "configured": true }));
    }
    else
    {
        println!("Nexus API key stored in Windows Credential Manager");
    }
    return Ok(());

}

pub(in crate::cli) fn handle_update_auth_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action: Option<String> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "status" | "set" | "clear" =>
            {
                if action.is_some()
                {
                    return Err(usage_error("update auth takes one action"));
                }
                action = Some(argument);
            }
            "--json" => json = true,
            other =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let action = action.unwrap_or_else(|| "status".to_string());
    return match action.as_str()
    {
        "status" => report_auth_status(json),

        "set" => store_auth_key(json),

        "clear" =>
        {
            clear_nexus_api_key()?;
            if json
            {
                println!("{}", serde_json::json!({ "configured": false }));
            }
            else
            {
                println!(
                    "Nexus API key cleared; an environment fallback may still be configured"
                );
            }
            Ok(())
        }
        // rust-panic: allow: the caller dispatches only the three action words this match names
        _ => unreachable!("action is one of status, set, clear"),
    };
}
