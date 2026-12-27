//! The game package's own doctor: its `diagnose` plugin inspects the install
//! from the neutral facts the host sends, and answers with findings.

use super::{Finding, Path, RunContent, wire_findings};
use crate::adapter_codecs::{CodecSet, ReadableFolder};
use crate::capabilities::{PluginOperation, PluginScope, resolve_operation_plugin};
use crate::prelude::AppError;

mod facts;
mod mod_targets;
mod runtime_facts;

/// The longest runtime profile name a plugin may report as switched on.
const MAX_PROFILE_CHARS: usize = 256;

/// What the game package's doctor found.
#[derive(Default)]
pub(super) struct Diagnosis
{
    pub(super) findings: Vec<Finding>,
    /// The runtime profile the game has switched on, for a runtime with one.
    pub(super) activated_profile: Option<String>,
}

/// Ask the package of the game at `game_root` to diagnose it. `inspected_root`
/// is the tree the active profile runs from: the game folder itself, or the
/// profile's built environment. A package without the plugin adds nothing; one
/// whose plugin fails, or answers something the host cannot use, is reported.
pub(super) fn diagnose(game_root: &Path, inspected_root: &Path, content: &RunContent) -> Diagnosis
{
    return run(game_root, inspected_root, content).unwrap_or_else(|error| {
        return Diagnosis {
            findings: vec![wire_findings::failure_finding(
                "doctor.diagnose_failed",
                "The game package's own checks could not run",
                &error,
            )],
            activated_profile: None,
        };
    });
}

fn run(game_root: &Path, inspected_root: &Path, content: &RunContent) -> Result<Diagnosis, AppError>
{
    let Some(plugin) =
        resolve_operation_plugin(PluginScope::GameRoot(game_root), PluginOperation::Diagnose)?
    else
    {
        return Ok(Diagnosis::default());
    };
    let request = facts::collect(game_root, inspected_root, content);
    let laid_over = content.laid_over(&request.readable_root);
    let response = CodecSet::invoke_plugin_in(
        &plugin,
        ReadableFolder::with(&request.readable_root, &laid_over),
        PluginOperation::Diagnose.id(),
        &request.payload,
    )?;
    return parse_answer(&response);
}

/// A `diagnose` answer the host accepts: findings, and the profile a runtime
/// has switched on when the plugin names one.
fn parse_answer(response: &serde_json::Value) -> Result<Diagnosis, AppError>
{
    let findings = wire_findings::parse(response)?;
    let activated_profile = match response.get("activated_profile")
    {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => Some(
            value
                .as_str()
                .filter(|profile| return is_profile_name(profile))
                .ok_or_else(|| {
                    return AppError::Usage(
                        "the plugin's `activated_profile` is not a profile name".to_string(),
                    );
                })?
                .to_string(),
        ),
    };
    return Ok(Diagnosis { findings, activated_profile });
}

fn is_profile_name(profile: &str) -> bool
{
    return profile.chars().count() <= MAX_PROFILE_CHARS && !profile.chars().any(char::is_control);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use serde_json::json;

    #[test]
    fn an_activated_profile_must_be_a_profile_name()
    {
        let named = parse_answer(&json!({ "findings": [], "activated_profile": "SAMM_stress" }))
            .expect("a profile name is accepted");
        assert_eq!(named.activated_profile.as_deref(), Some("SAMM_stress"));
        let absent = parse_answer(&json!({ "findings": [], "activated_profile": null }))
            .expect("a runtime without a profile is accepted");
        assert_eq!(absent.activated_profile, None);
        for refused in [json!(7), json!("two\nlines"), json!("x".repeat(MAX_PROFILE_CHARS + 1))]
        {
            assert!(
                parse_answer(&json!({ "findings": [], "activated_profile": refused })).is_err(),
                "{refused}"
            );
        }
    }
}
