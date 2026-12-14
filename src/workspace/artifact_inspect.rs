//! Format-aware inspection of linked experiment artifacts.
//!
//! A linked artifact is evidence only if its bytes are what its provider and
//! format claim. This module validates the two formats the manager currently
//! understands:
//!
//! - an Input Lab / XVPE capture trace, in the canonical XVPE
//!   `xvpe-trainer-capture::InputTrace` shape (`profile`, `arrivals`, optional
//!   `sticks`, `triggers`, `pointers`, `clicks`) as TOML or JSON. The canonical
//!   crate is an application crate in the XVPE workspace and is not published,
//!   so the manager validates the documented wire shape rather than linking it;
//! - an emulator save state, identified by its declared format or extension,
//!   with structural bounds. The manager never claims to parse a third-party
//!   machine-state layout it has no contract for.
//!
//! Anything else is an opaque artifact: hashed and allowed, with a note that no
//! format validation was performed. A declared format that fails validation is
//! refused, so an artifact cannot quietly claim to be a trace it is not.
use crate::prelude::*;

mod input_trace;
mod emulator_state;
mod pcsx2_state;
mod emulator_context;

pub(crate) use self::input_trace::{
    InputTraceSummary, duration_nanos, trace_value_from_bytes, validate_trace_value,
};
use self::input_trace::{is_trace_format, parse_trace};
pub(crate) use self::emulator_state::{EmulatorMemoryEntry, EmulatorStateSummary};
use self::emulator_state::inspect_emulator;
use self::pcsx2_state::{Pcsx2Slots, apply_pcsx2_summary, inspect_pcsx2_state};
pub(crate) use self::emulator_context::EmulatorContext;
use self::emulator_context::read_emulator_context;

/// A trace larger than this is refused before parsing; the bound is a resource
/// guard, not a claim about how long a legitimate session may be.
const MAX_TRACE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ArtifactInspection
{
    pub(crate) path: String,
    pub(crate) provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
    /// `input-trace`, `emulator-state`, `opaque` or `directory`.
    pub(crate) kind: String,
    pub(crate) valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) trace: Option<InputTraceSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) emulator: Option<EmulatorStateSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) emulator_context: Option<EmulatorContext>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

fn normalized_value(value: Option<&str>) -> Option<String>
{
    return value
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());
}

/// Validate an artifact without modifying or copying it.
pub(crate) fn inspect_artifact(
    provider: &str,
    declared_format: Option<&str>,
    path: &Path,
) -> Result<ArtifactInspection, AppError>
{
    let provider = provider.trim().to_ascii_lowercase();
    let declared = normalized_value(declared_format);
    let mut notes = Vec::new();
    let mut format = declared.clone();
    let mut kind = "opaque".to_string();
    let mut valid = true;
    let mut trace = None;
    let mut emulator = None;
    let mut emulator_context = None;

    if path.is_dir()
    {
        kind = "directory".to_string();
        notes.push("directory artifact: hashed as a tree, not format-validated".to_string());
    }
    else if provider == "emulator"
    {
        kind = "emulator-state".to_string();
        let inspection = inspect_emulator(path, declared.as_deref(), &mut notes);
        format = inspection.format;
        valid &= inspection.valid;
        emulator = inspection.summary;
        match read_emulator_context(path, &mut notes)
        {
            Ok(Some(context)) => emulator_context = Some(context),
            Ok(None) =>
            {
                notes.push(
                    "no emulator context sidecar; core version, guest image, configuration and determinism are unknown"
                        .to_string(),
                );
            }
            Err(()) =>
            {
                valid = false;
            }
        }
    }
    else if provider == "input-lab" || provider == "xvpe"
    {
        let extension_trace = path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|extension| {
                extension.eq_ignore_ascii_case("toml")
                    || extension.eq_ignore_ascii_case("json")
            });
        let must_be_trace = is_trace_format(declared.as_deref());
        let inspect_as_trace = must_be_trace || (declared.is_none() && extension_trace);
        let metadata = fs::metadata(path)?;
        if metadata.len() > MAX_TRACE_BYTES
        {
            if must_be_trace
            {
                notes.push(format!(
                    "input trace is {} bytes, above the {MAX_TRACE_BYTES}-byte bound",
                    metadata.len()
                ));
                valid = false;
            }
            else
            {
                notes.push(format!(
                    "artifact is {} bytes, too large to inspect as an input trace",
                    metadata.len()
                ));
            }
        }
        else if inspect_as_trace
        {
            let bytes = fs::read(path)
                .with_context(|| format!("read input trace {}", path.display()))?;
            let mut trace_notes = Vec::new();
            let parsed = parse_trace(&bytes, &mut trace_notes);
            let summary = parsed.summary;
            let looks_like = parsed.looks_like_input_trace;
            if summary.is_some()
            {
                kind = "input-trace".to_string();
                format = Some(
                    declared
                        .clone()
                        .unwrap_or_else(|| "xvpe-input-trace".to_string()),
                );
                trace = summary;
                notes.extend(trace_notes);
            }
            else if must_be_trace || looks_like
            {
                valid = false;
                notes.extend(trace_notes);
                notes.push(format!(
                    "declared {} trace does not match the canonical InputTrace contract",
                    declared.as_deref().unwrap_or("input")
                ));
            }
            else
            {
                notes.extend(trace_notes);
                notes.push(
                    "artifact is not structured as an InputTrace; treating it as an opaque recording"
                        .to_string(),
                );
            }
        }
        else
        {
            notes.push(format!(
                "artifact is linked as provider `{provider}` with format `{}`; no format validation was applied",
                declared.as_deref().unwrap_or("unspecified")
            ));
        }
    }
    else
    {
        notes.push(format!(
            "no format validator for provider `{provider}`; the artifact is hashed and stored as evidence only"
        ));
    }
    return Ok(ArtifactInspection {
        path: path.display().to_string(),
        provider,
        format,
        kind,
        valid,
        trace,
        emulator,
        emulator_context,
        notes,
    });
}

#[cfg(test)]
mod tests;
