//! Package-declared compiled doctor profile dispatch. Profile ids and the
//! collectors they select live with the compiled game doctors, not in host core.

use super::finding::Finding;
use super::{
    DoctorContext, SaintsRowContext, collect_gta_iv_findings, collect_gta_v_findings,
    collect_saints_row_findings,
};
use std::path::Path;

/// Inputs a package-declared compiled doctor profile runs with.
pub struct CompiledDoctorInput<'a>
{
    pub profile_id: &'a str,
    pub game_root: &'a Path,
    pub install_root: &'a Path,
    pub episodes: &'a [String],
    pub variant_executables: &'a [String],
    pub runtime_logs: &'a [String],
    pub runtime_patch_names: &'a [String],
    pub runtime_patch_prefixes: &'a [String],
    pub max_log_tail_bytes: u64,
    pub max_control_file_bytes: u64,
    pub provider_hint: &'a dyn Fn(&[&str]) -> Option<String>,
    pub read_text: &'a dyn Fn(&Path) -> String,
    pub read_capped: &'a dyn Fn(&Path, u64) -> Result<String, String>,
    pub pe_large_address_aware: &'a dyn Fn(&Path) -> Option<bool>,
}

/// Run the compiled collector a package's doctor profile names, or `None` when
/// the profile has no compiled collector and the host should use its generic
/// path.
pub fn collect_compiled_doctor_findings(input: &CompiledDoctorInput<'_>) -> Option<Vec<Finding>>
{
    return match input.profile_id
    {
        "rage-iv" =>
        {
            let context = DoctorContext {
                game_root: input.game_root,
                runtime_logs: input.runtime_logs,
                provider_hint: input.provider_hint,
            };
            Some(collect_gta_iv_findings(&context, input.episodes))
        }
        "rage-v" =>
        {
            let context = DoctorContext {
                game_root: input.game_root,
                runtime_logs: input.runtime_logs,
                provider_hint: input.provider_hint,
            };
            Some(collect_gta_v_findings(&context))
        }
        "volition-juiced" | "volition-legacy" | "volition-remastered" =>
        {
            let context = SaintsRowContext {
                game_root: input.game_root,
                install_root: input.install_root,
                variant_executables: input.variant_executables,
                runtime_patch_names: input.runtime_patch_names,
                runtime_patch_prefixes: input.runtime_patch_prefixes,
                max_log_tail_bytes: input.max_log_tail_bytes,
                max_control_file_bytes: input.max_control_file_bytes,
                read_text: input.read_text,
                read_capped: input.read_capped,
                pe_large_address_aware: input.pe_large_address_aware,
            };
            Some(collect_saints_row_findings(&context, input.profile_id))
        }
        _ => None,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::path::Path;

    fn no_provider_hint(_: &[&str]) -> Option<String>
    {
        return None;
    }

    fn empty_text(_: &Path) -> String
    {
        return String::new();
    }

    fn no_bounded_text(_: &Path, _limit: u64) -> Result<String, String>
    {
        return Ok(String::new());
    }

    fn no_pe_info(_: &Path) -> Option<bool>
    {
        return None;
    }

    #[test]
    fn an_open_package_doctor_profile_selects_no_compiled_collector()
    {
        let input = CompiledDoctorInput {
            profile_id: "seventh-doctor",
            game_root: Path::new("."),
            install_root: Path::new("."),
            episodes: &[],
            variant_executables: &[],
            runtime_logs: &[],
            runtime_patch_names: &[],
            runtime_patch_prefixes: &[],
            max_log_tail_bytes: 0,
            max_control_file_bytes: 0,
            provider_hint: &no_provider_hint,
            read_text: &empty_text,
            read_capped: &no_bounded_text,
            pe_large_address_aware: &no_pe_info,
        };
        assert!(
            collect_compiled_doctor_findings(&input).is_none(),
            "a package-contributed open doctor profile is not dispatched into a compiled collector"
        );
    }
}
