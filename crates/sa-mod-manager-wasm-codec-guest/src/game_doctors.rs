//! Guest JSON operations for the package-declared game doctor plugin.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn request_text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

fn request_strings(request: &Value, key: &str) -> Vec<String>
{
    return request
        .get(key)
        .and_then(Value::as_array)
        .map(|items| return items.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
}

fn slash_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

fn provider_hint_map(request: &Value) -> std::collections::BTreeMap<String, String>
{
    let mut map = std::collections::BTreeMap::new();
    if let Some(entries) = request.get("hints").and_then(Value::as_object)
    {
        for (key, value) in entries
        {
            if let Some(text) = value.as_str()
            {
                map.insert(key.clone(), text.to_string());
            }
        }
    }
    return map;
}

fn hint_lookup(
    hints: &std::collections::BTreeMap<String, String>,
    names: &[&str],
) -> Option<String>
{
    let key = names.join("|");
    return hints.get(&key).cloned();
}

fn decode_text(bytes: &[u8]) -> String
{
    let text = if let Some(body) = bytes.strip_prefix(&[0xFF, 0xFE])
    {
        let units: Vec<u16> = body
            .chunks_exact(2)
            .map(|pair| return u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    }
    else if let Some(body) = bytes.strip_prefix(&[0xFE, 0xFF])
    {
        let units: Vec<u16> = body
            .chunks_exact(2)
            .map(|pair| return u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    }
    else if bytes.len() >= 4
        && bytes
            .iter()
            .skip(1)
            .step_by(2)
            .filter(|byte| **byte == 0)
            .count()
            .saturating_mul(2)
            > bytes.len() / 2
    {
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| return u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16_lossy(&units)
    }
    else if let Ok(text) = std::str::from_utf8(bytes)
    {
        text.to_string()
    }
    else
    {
        bytes.iter().map(|byte| return char::from(*byte)).collect()
    };
    return text
        .trim_start_matches('\u{feff}')
        .chars()
        .filter(|character| !character.is_control())
        .collect::<String>()
        .trim()
        .to_string();
}

fn read_text(path: &Path) -> String
{
    return sa_mod_manager_file_system::sandbox_fs::read(path)
        .map(|bytes| return decode_text(&bytes))
        .unwrap_or_default();
}

fn read_capped(path: &Path, limit: u64) -> Result<String, String>
{
    let bytes = sa_mod_manager_file_system::sandbox_fs::read(path).map_err(|error| return error.to_string())?;
    let limit = usize::try_from(limit).unwrap_or(bytes.len());
    let slice = bytes.get(..bytes.len().min(limit)).unwrap_or(&[]);
    return Ok(decode_text(slice));
}

fn pe_large_address_aware(path: &Path) -> Option<bool>
{
    let bytes = sa_mod_manager_file_system::sandbox_fs::read(path).ok()?;
    let lfanew = u32::from_le_bytes(bytes.get(0x3C..0x40)?.try_into().ok()?) as usize;
    let header = bytes.get(lfanew..)?;
    if header.len() < 4 || header.get(..4)? != b"PE\0\0"
    {
        return None;
    }
    let characteristics = u16::from_le_bytes(header.get(4 + 18..4 + 20)?.try_into().ok()?);
    return Some(characteristics & 0x0020 != 0);
}

fn severity_id(severity: sa_mod_manager_game_doctors::Severity) -> &'static str
{
    return match severity
    {
        sa_mod_manager_game_doctors::Severity::Info => "info",
        sa_mod_manager_game_doctors::Severity::Warning => "warning",
        sa_mod_manager_game_doctors::Severity::Error => "error",
    };
}

fn findings_json(findings: Vec<sa_mod_manager_game_doctors::Finding>) -> Value
{
    let items: Vec<Value> = findings
        .into_iter()
        .map(|finding| {
            return json!({
                "id": finding.id,
                "severity": severity_id(finding.severity),
                "category": finding.category,
                "title": finding.title,
                "detail": finding.detail,
                "evidence": finding.evidence,
                "suppressed": finding.suppressed,
                "suggested_fix": finding.suggested_fix,
            });
        })
        .collect();
    return json!({ "findings": items });
}

fn configure_root(request: &Value)
{
    let root = request_text(request, "root");
    if !root.is_empty()
    {
        sa_mod_manager_file_system::sandbox_fs::configure_root(Path::new(&root));
    }
}

pub(super) fn handle(request: &Value) -> Value
{
    let action = request_text(request, "action");
    if action == "provider_sets"
    {
        return json!({ "sets": sa_mod_manager_game_doctors::provider_hint_sets() });
    }
    configure_root(request);
    let hints = provider_hint_map(request);
    let hint_closure = |names: &[&str]| return hint_lookup(&hints, names);
    return match action
    {
        "compiled" =>
        {
            let game_root = PathBuf::from(request_text(request, "game_root"));
            let install_root = PathBuf::from(request_text(request, "install_root"));
            let episodes = request_strings(request, "episodes");
            let variant_executables = request_strings(request, "variant_executables");
            let runtime_logs = request_strings(request, "runtime_logs");
            let runtime_patch_names = request_strings(request, "runtime_patch_names");
            let runtime_patch_prefixes = request_strings(request, "runtime_patch_prefixes");
            let read_text_closure = |path: &Path| return read_text(path);
            let read_capped_closure = |path: &Path, limit: u64| return read_capped(path, limit);
            let pe_closure = |path: &Path| return pe_large_address_aware(path);
            let input = sa_mod_manager_game_doctors::CompiledDoctorInput {
                profile_id: request_text(request, "profile_id"),
                game_root: &game_root,
                install_root: &install_root,
                episodes: &episodes,
                variant_executables: &variant_executables,
                runtime_logs: &runtime_logs,
                runtime_patch_names: &runtime_patch_names,
                runtime_patch_prefixes: &runtime_patch_prefixes,
                max_log_tail_bytes: request.get("max_log_tail_bytes").and_then(Value::as_u64).unwrap_or(0),
                max_control_file_bytes: request.get("max_control_file_bytes").and_then(Value::as_u64).unwrap_or(0),
                provider_hint: &hint_closure,
                read_text: &read_text_closure,
                read_capped: &read_capped_closure,
                pe_large_address_aware: &pe_closure,
            };
            match sa_mod_manager_game_doctors::collect_compiled_doctor_findings(&input)
            {
                Some(findings) => findings_json(findings),
                None => json!({ "findings": null }),
            }
        }
        "gta_iv" | "gta_v" =>
        {
            let game_root = PathBuf::from(request_text(request, "game_root"));
            let runtime_logs = request_strings(request, "runtime_logs");
            let context = sa_mod_manager_game_doctors::DoctorContext {
                game_root: &game_root,
                runtime_logs: &runtime_logs,
                provider_hint: &hint_closure,
            };
            if action == "gta_iv"
            {
                let episodes = request_strings(request, "episodes");
                findings_json(sa_mod_manager_game_doctors::collect_gta_iv_findings(&context, &episodes))
            }
            else
            {
                findings_json(sa_mod_manager_game_doctors::collect_gta_v_findings(&context))
            }
        }
        "saints_row" =>
        {
            let game_root = PathBuf::from(request_text(request, "game_root"));
            let install_root = PathBuf::from(request_text(request, "install_root"));
            let variant_executables = request_strings(request, "variant_executables");
            let runtime_patch_names = request_strings(request, "runtime_patch_names");
            let runtime_patch_prefixes = request_strings(request, "runtime_patch_prefixes");
            let read_text_closure = |path: &Path| return read_text(path);
            let read_capped_closure = |path: &Path, limit: u64| return read_capped(path, limit);
            let pe_closure = |path: &Path| return pe_large_address_aware(path);
            let context = sa_mod_manager_game_doctors::SaintsRowContext {
                game_root: &game_root,
                install_root: &install_root,
                variant_executables: &variant_executables,
                runtime_patch_names: &runtime_patch_names,
                runtime_patch_prefixes: &runtime_patch_prefixes,
                max_log_tail_bytes: request.get("max_log_tail_bytes").and_then(Value::as_u64).unwrap_or(0),
                max_control_file_bytes: request.get("max_control_file_bytes").and_then(Value::as_u64).unwrap_or(0),
                read_text: &read_text_closure,
                read_capped: &read_capped_closure,
                pe_large_address_aware: &pe_closure,
            };
            findings_json(sa_mod_manager_game_doctors::collect_saints_row_findings(
                &context,
                request_text(request, "doctor_profile"),
            ))
        }
        "gta_sa" =>
        {
            let game_root = PathBuf::from(request_text(request, "game_root"));
            let runtime_root = PathBuf::from(request_text(request, "runtime_root"));
            let baseline = request.get("baseline").and_then(Value::as_object).map(|baseline| {
                return sa_mod_manager_game_doctors::BaselineDrift {
                    changed: baseline
                        .get("changed")
                        .and_then(Value::as_array)
                        .map(|items| return items.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default(),
                    missing: baseline
                        .get("missing")
                        .and_then(Value::as_array)
                        .map(|items| return items.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default(),
                };
            });
            let dependencies: Vec<sa_mod_manager_game_doctors::DependencyInput> = request
                .get("dependencies")
                .and_then(Value::as_array)
                .map(|items| {
                    return items
                        .iter()
                        .map(|item| {
                            return sa_mod_manager_game_doctors::DependencyInput {
                                id: request_text(item, "id").to_string(),
                                name: request_text(item, "name").to_string(),
                                found: item.get("found").and_then(Value::as_bool).unwrap_or(false),
                                optional: item.get("optional").and_then(Value::as_bool).unwrap_or(false),
                                required_by: item
                                    .get("required_by")
                                    .and_then(Value::as_array)
                                    .map(|names| return names.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                    .unwrap_or_default(),
                                has_source: item.get("has_source").and_then(Value::as_bool).unwrap_or(false),
                            };
                        })
                        .collect();
                })
                .unwrap_or_default();
            let infrastructure: Vec<sa_mod_manager_game_doctors::InfrastructureCheck> = request
                .get("infrastructure")
                .and_then(Value::as_array)
                .map(|items| {
                    return items
                        .iter()
                        .map(|item| {
                            return sa_mod_manager_game_doctors::InfrastructureCheck {
                                label: request_text(item, "label").to_string(),
                                relative: request_text(item, "relative").to_string(),
                                present: item.get("present").and_then(Value::as_bool).unwrap_or(false),
                                provider_files: item
                                    .get("provider_files")
                                    .and_then(Value::as_array)
                                    .map(|files| return files.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                    .unwrap_or_default(),
                                requirement: item.get("requirement").and_then(Value::as_str).map(str::to_string),
                                from_settings: item.get("from_settings").and_then(Value::as_bool).unwrap_or(false),
                                missing_severity: item.get("missing_severity").and_then(Value::as_str).map(str::to_string),
                                missing_title: item.get("missing_title").and_then(Value::as_str).map(str::to_string),
                            };
                        })
                        .collect();
                })
                .unwrap_or_default();
            let bootstrap_executable_names = request_strings(request, "bootstrap_executable_names");
            let cleo_runtime = match request_text(request, "cleo_runtime")
            {
                "cleo4" => sa_mod_manager_game_doctors::CleoRuntime::Cleo4,
                "cleo5" => sa_mod_manager_game_doctors::CleoRuntime::Cleo5,
                "present" => sa_mod_manager_game_doctors::CleoRuntime::Present,
                _ => sa_mod_manager_game_doctors::CleoRuntime::Absent,
            };
            let cleo_diagnostics = request.get("cleo_diagnostics").and_then(Value::as_object).map(|value| {
                return sa_mod_manager_game_doctors::CleoDiagnostics {
                    blacklisted_plugins: value
                        .get("blacklisted_plugins")
                        .and_then(Value::as_array)
                        .map(|items| return items.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default(),
                    fxt_conflicts: value
                        .get("fxt_conflicts")
                        .and_then(Value::as_array)
                        .map(|items| {
                            return items
                                .iter()
                                .map(|item| {
                                    return sa_mod_manager_game_doctors::TextKeyConflict {
                                        key: request_text(item, "key").to_string(),
                                        files: item
                                            .get("files")
                                            .and_then(Value::as_array)
                                            .map(|files| return files.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                            .unwrap_or_default(),
                                    };
                                })
                                .collect();
                        })
                        .unwrap_or_default(),
                    script_issues: value
                        .get("script_issues")
                        .and_then(Value::as_array)
                        .map(|items| {
                            return items
                                .iter()
                                .map(|item| {
                                    return sa_mod_manager_game_doctors::CleoScriptIssue {
                                        script: request_text(item, "script").to_string(),
                                        missing_plugins: item
                                            .get("missing_plugins")
                                            .and_then(Value::as_array)
                                            .map(|names| return names.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                            .unwrap_or_default(),
                                        capabilities: item
                                            .get("capabilities")
                                            .and_then(Value::as_array)
                                            .map(|names| return names.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                            .unwrap_or_default(),
                                    };
                                })
                                .collect();
                        })
                        .unwrap_or_default(),
                };
            });
            let context = sa_mod_manager_game_doctors::GtaSaContext {
                game_root: &game_root,
                runtime_root: &runtime_root,
                baseline,
                dependencies: &dependencies,
                infrastructure: &infrastructure,
                bootstrap_executable_names: &bootstrap_executable_names,
                cleo_runtime,
                cleo_diagnostics: cleo_diagnostics.as_ref(),
                provider_hint: &hint_closure,
            };
            findings_json(sa_mod_manager_game_doctors::collect_gta_sa_findings(&context))
        }
        "game_version" =>
        {
            let incompatible: Vec<(String, String, Option<String>, bool)> = request
                .get("incompatible_mods")
                .and_then(Value::as_array)
                .map(|items| {
                    return items
                        .iter()
                        .map(|item| {
                            return (
                                request_text(item, "id").to_string(),
                                request_text(item, "reason").to_string(),
                                item.get("evidence").and_then(Value::as_str).map(str::to_string),
                                item.get("block").and_then(Value::as_bool).unwrap_or(false),
                            );
                        })
                        .collect();
                })
                .unwrap_or_default();
            let inputs: Vec<sa_mod_manager_game_doctors::IncompatibleModInput<'_>> = incompatible
                .iter()
                .map(|(id, reason, evidence, block)| {
                    return sa_mod_manager_game_doctors::IncompatibleModInput {
                        id,
                        reason,
                        evidence: evidence.as_deref(),
                        block: *block,
                    };
                })
                .collect();
            let display = request_text(request, "display");
            let variant = request_text(request, "variant");
            let evidence = request_strings(request, "evidence");
            let previous_display = request.get("previous_display").and_then(Value::as_str);
            let input = sa_mod_manager_game_doctors::GameVersionDoctorInput {
                display,
                variant,
                build_id: request.get("build_id").and_then(Value::as_u64),
                evidence: &evidence,
                changed: request.get("changed").and_then(Value::as_bool).unwrap_or(false),
                previous_display,
                incompatible_mods: &inputs,
            };
            findings_json(sa_mod_manager_game_doctors::collect_game_version_findings(&input))
        }
        "modloader_stale" =>
        {
            let input = sa_mod_manager_game_doctors::StalePruneInput {
                removed_profiles: request_strings(request, "removed_profiles"),
                reset_active_profile: request.get("reset_active_profile").and_then(Value::as_bool).unwrap_or(false),
            };
            findings_json(sa_mod_manager_game_doctors::collect_modloader_stale_findings(&input))
        }
        "modloader_ini" =>
        {
            let modloader_folder = PathBuf::from(request_text(request, "modloader_folder"));
            let config_file = PathBuf::from(request_text(request, "config_file"));
            let asi_names = request_strings(request, "asi_names");
            let runtime_root = PathBuf::from(request_text(request, "runtime_root"));
            let ini_text = request.get("ini_text").and_then(Value::as_str);
            let manager_profile = request_text(request, "manager_profile");
            let managed_profile = request_text(request, "managed_profile");
            let context = sa_mod_manager_game_doctors::ModloaderIniContext {
                modloader_folder: &modloader_folder,
                config_file: &config_file,
                asi_names: &asi_names,
                runtime_root: &runtime_root,
                ini_text,
                manager_profile,
                managed_profile,
            };
            let (raw, active) = sa_mod_manager_game_doctors::collect_modloader_ini_findings(&context);
            let mut value = findings_json(raw);
            if let Some(object) = value.as_object_mut()
            {
                object.insert("active".to_string(), json!(active));
            }
            value
        }
        "modloader_log" =>
        {
            let errors = request_strings(request, "errors");
            let warnings = request_strings(request, "warnings");
            let version = request.get("version").and_then(Value::as_str);
            let truncated = request.get("truncated").and_then(Value::as_bool).unwrap_or(false);
            findings_json(sa_mod_manager_game_doctors::collect_modloader_log_fields(
                version,
                &errors,
                &warnings,
                truncated,
            ))
        }
        "unmanaged_modloader" =>
        {
            let modloader_folder = PathBuf::from(request_text(request, "modloader_folder"));
            let mods: Vec<sa_mod_manager_game_doctors::ModTargetInput> = request
                .get("mods")
                .and_then(Value::as_array)
                .map(|items| {
                    return items
                        .iter()
                        .map(|item| {
                            return sa_mod_manager_game_doctors::ModTargetInput {
                                id: request_text(item, "id").to_string(),
                                name: item.get("name").and_then(Value::as_str).map(str::to_string),
                                targets: item
                                    .get("targets")
                                    .and_then(Value::as_array)
                                    .map(|targets| return targets.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                    .unwrap_or_default(),
                            };
                        })
                        .collect();
                })
                .unwrap_or_default();
            let installed_folders = request_strings(request, "installed_folders");
            let active_profile = request_text(request, "active_profile");
            let context = sa_mod_manager_game_doctors::UnmanagedModloaderContext {
                modloader_folder: &modloader_folder,
                mods: &mods,
                installed_folders: &installed_folders,
                active_profile,
            };
            findings_json(sa_mod_manager_game_doctors::collect_unmanaged_modloader_findings(&context))
        }
        "steam_integration" =>
        {
            let input = sa_mod_manager_game_doctors::SteamIntegrationInput {
                library: request.get("library").and_then(Value::as_str),
                app_id: request.get("app_id").and_then(Value::as_str),
                name: request.get("name").and_then(Value::as_str),
                root: request_text(request, "root_value"),
                state_flags: request.get("state_flags").and_then(Value::as_u64),
            };
            findings_json(sa_mod_manager_game_doctors::steam_integration_findings(&input))
        }
        "special_k_integration" =>
        {
            let instances: Vec<(String, Option<String>, Option<String>, Vec<String>)> = request
                .get("instances")
                .and_then(Value::as_array)
                .map(|items| {
                    return items
                        .iter()
                        .map(|item| {
                            return (
                                request_text(item, "root").to_string(),
                                item.get("profile").and_then(Value::as_str).map(str::to_string),
                                item.get("crash_log").and_then(Value::as_str).map(str::to_string),
                                item.get("blacklist_matches")
                                    .and_then(Value::as_array)
                                    .map(|matches| return matches.iter().filter_map(Value::as_str).map(str::to_string).collect())
                                    .unwrap_or_default(),
                            );
                        })
                        .collect();
                })
                .unwrap_or_default();
            let inputs: Vec<sa_mod_manager_game_doctors::SpecialKInstanceInput<'_>> = instances
                .iter()
                .map(|(root, profile, crash_log, matches)| {
                    return sa_mod_manager_game_doctors::SpecialKInstanceInput {
                        root,
                        profile: profile.as_deref(),
                        crash_log: crash_log.as_deref(),
                        blacklist_matches: matches,
                    };
                })
                .collect();
            findings_json(sa_mod_manager_game_doctors::special_k_integration_findings(
                request_text(request, "special_k_root"),
                &inputs,
            ))
        }
        "special_k_local" =>
        {
            let input = sa_mod_manager_game_doctors::SpecialKLocalInput {
                environment_root: request.get("environment_root").and_then(Value::as_str),
                proxy: request.get("proxy").and_then(Value::as_str),
            };
            findings_json(vec![sa_mod_manager_game_doctors::special_k_local_finding(&input)])
        }
        _ => json!({ "error": format!("unknown game_doctors action `{action}`") }),
    };
}

pub(super) fn root_for(paths: &[&Path]) -> Result<PathBuf, String>
{
    let mut parents: Vec<PathBuf> = paths
        .iter()
        .map(|path| return path.parent().map(Path::to_path_buf).unwrap_or_else(|| return path.to_path_buf()))
        .collect();
    let Some(first) = parents.first().cloned() else
    {
        return Err("no paths supplied".to_string());
    };
    let mut root = first;
    for parent in &parents
    {
        while !parent.starts_with(&root)
        {
            let Some(next) = root.parent() else
            {
                return Err("paths do not share a common root".to_string());
            };
            if next == root
            {
                return Err("paths do not share a common root".to_string());
            }
            root = next.to_path_buf();
        }
    }
    return Ok(root);
}

pub(super) fn slash(path: &Path) -> String
{
    return slash_path(path);
}
