use crate::prelude::*;

mod pe_header;
mod component_checks;

pub(crate) use self::pe_header::pe_large_address_aware;
use self::component_checks::CheckSpec;
use self::component_checks::check_file;
use self::component_checks::check_dir;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapCheck
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) required: bool,
    pub(crate) present: bool,
    pub(crate) ok: bool,
    pub(crate) detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    pub(crate) checks: Vec<BootstrapCheck>,
    pub(crate) errors: usize,
    pub(crate) warnings: usize,
}

pub(crate) fn collect_bootstrap_report(game_root: &Path) -> BootstrapReport
{
    let context = crate::game::GameContext::resolve(game_root);
    let spec = if context.install.is_some()
    {
        context
            .compiled_package()
            .and_then(|package| package.bootstrap.clone())
    }
    else
    {
        context.bootstrap_spec()
    };
    let Some(spec) = spec else
    {
        return finish_bootstrap_report(game_root, Vec::new());
    };
    let Some(strategy) = spec.strategy.as_ref() else
    {
        return finish_bootstrap_report(game_root, Vec::new());
    };
    return match strategy
    {
        crate::game::BootstrapStrategy::VerificationRules =>
        {
            collect_spec_bootstrap(game_root, &spec)
        }
        crate::game::BootstrapStrategy::Custom(strategy_text) =>
        {
            let checks = (|| -> Result<Vec<BootstrapCheck>, AppError> {
                let strategy_id = crate::model::StrategyId::parse(strategy_text).map_err(|reason| {
                    return AppError::Usage(format!("bootstrap strategy `{strategy_text}`: {reason}"));
                })?;
                let plugin = context
                    .strategy_plugin(crate::model::StrategyConcern::Bootstrap, &strategy_id)
                    .ok_or_else(|| {
                        return AppError::Usage(format!(
                            "bootstrap strategy `{strategy_id}` has no plugin declared for the bootstrap concern"
                        ));
                    })?;
                return collect_custom_bootstrap_with_plugin(plugin, game_root, &strategy_id);
            })();
            match checks
            {
                Ok(checks) => finish_bootstrap_report(game_root, checks),
                Err(err) =>
                {
                    finish_bootstrap_report(
                        game_root,
                        vec![BootstrapCheck {
                            id: "package-bootstrap-strategy".to_string(),
                            label: format!("package bootstrap strategy `{strategy_text}`"),
                            path: String::new(),
                            required: true,
                            present: false,
                            ok: false,
                            detail: err.to_string(),
                        }],
                    )
                }
            }
        }
    };
}

fn collect_custom_bootstrap_with_plugin(
    plugin: &crate::capabilities::package_store::ExternalPluginSpec,
    game_root: &Path,
    strategy_id: &crate::model::StrategyId,
) -> Result<Vec<BootstrapCheck>, AppError>
{
    if !plugin.declares_operation(crate::capabilities::PluginOperation::ResolveBootstrap)
    {
        return Err(AppError::Usage(format!(
            "bootstrap strategy `{strategy_id}` plugin `{}` does not declare `resolve_bootstrap`",
            plugin.id
        )));
    }
    let response = crate::adapter_codecs::CodecSet::invoke_plugin(
        plugin,
        game_root,
        crate::capabilities::PluginOperation::ResolveBootstrap.id(),
        &serde_json::json!({ "strategy": strategy_id.as_str() }),
    )?;
    let invalid = |reason: String| {
        return AppError::Usage(format!(
            "plugin `{}` bootstrap strategy `{strategy_id}`: {reason}",
            plugin.id
        ));
    };
    let Some(entries) = response.get("checks").and_then(serde_json::Value::as_array) else
    {
        return Err(invalid("response must have a `checks` array".to_string()));
    };
    let mut checks = Vec::with_capacity(entries.len());
    let mut seen = BTreeSet::new();
    for entry in entries
    {
        let Some(object) = entry.as_object() else
        {
            return Err(invalid("each check must be an object".to_string()));
        };
        let text = |key: &str| -> Result<String, AppError> {
            let Some(value) = object.get(key).and_then(serde_json::Value::as_str) else
            {
                return Err(invalid(format!("each check needs a string `{key}`")));
            };
            return Ok(value.to_string());
        };
        let boolean = |key: &str| -> Result<bool, AppError> {
            let Some(value) = object.get(key).and_then(serde_json::Value::as_bool) else
            {
                return Err(invalid(format!("each check needs a boolean `{key}`")));
            };
            return Ok(value);
        };
        let id = text("id")?;
        if id.trim().is_empty()
        {
            return Err(invalid("check `id` must not be empty".to_string()));
        }
        if !seen.insert(id.clone())
        {
            return Err(invalid(format!("duplicate check id `{id}`")));
        }
        checks.push(BootstrapCheck {
            id,
            label: text("label")?,
            path: text("path")?,
            required: boolean("required")?,
            present: boolean("present")?,
            ok: boolean("ok")?,
            detail: text("detail")?,
        });
    }
    return Ok(checks);
}

/// Run the checks a package's `bootstrap.toml` declares: file/folder checks
/// first, then large-address-aware flags for the declared executables.
fn collect_spec_bootstrap(
    game_root: &Path,
    spec: &crate::capabilities::package_store::BootstrapSpec,
) -> BootstrapReport
{
    let mut checks = Vec::new();
    for executable in &spec.executables
    {
        let mut paths: Vec<&str> = vec![executable.path.as_str()];
        paths.extend(executable.alternatives.iter().map(String::as_str));
        let found = paths
            .iter()
            .map(|relative| game_root.join(relative))
            .find(|path| path.is_file());
        let Some(exe) = found else
        {
            checks.push(BootstrapCheck {
                id: executable.id.clone(),
                label: executable.label.clone(),
                path: paths.join(" | "),
                required: executable.required,
                present: false,
                ok: false,
                detail: "No executable found".to_string(),
            });
            continue;
        };
        let version = detect_game_version(game_root, &exe);
        let laa = pe_large_address_aware(&exe);
        let version_ok = !executable.require_cleo_supported_version || version.is_cleo_supported();
        let laa_ok = !executable.require_laa || laa.unwrap_or(false);
        checks.push(BootstrapCheck {
            id: executable.id.clone(),
            label: executable.label.clone(),
            path: exe.display().to_string(),
            required: executable.required,
            present: true,
            ok: version_ok && laa_ok,
            detail: format!(
                "version {version}; LAA {}",
                match laa
                {
                    Some(true) => "yes",
                    Some(false) => "NO",
                    None => "unknown",
                }
            ),
        });
    }
    for check in &spec.checks
    {
        let required = check.required && check_condition_holds(game_root, check);
        let mut paths: Vec<&str> = vec![check.path.as_str()];
        paths.extend(check.alternatives.iter().map(String::as_str));
        if paths.len() == 1
        {
            let check_spec = CheckSpec {
                id: &check.id,
                label: &check.label,
                relative: check.path.as_str(),
                required,
            };
            if check.directory
            {
                check_dir(game_root, check_spec, &mut checks);
            }
            else
            {
                check_file(game_root, check_spec, &mut checks);
            }
        }
        else
        {
            let mut present_names = Vec::new();
            for relative in &paths
            {
                let path = game_root.join(relative);
                let present = if check.directory
                {
                    path.is_dir()
                }
                else
                {
                    path.is_file()
                };
                if present
                {
                    present_names.push(*relative);
                }
            }
            let ok = !present_names.is_empty();
            checks.push(BootstrapCheck {
                id: check.id.clone(),
                label: check.label.clone(),
                path: paths.join(" | "),
                required,
                present: ok,
                ok,
                detail: if ok
                {
                    format!("{} present", present_names.join(", "))
                }
                else
                {
                    "missing".to_string()
                },
            });
        }
    }
    for laa in &spec.large_address_aware
    {
        let path = game_root.join(&laa.path);
        if !path.is_file()
        {
            continue;
        }
        let Some(is_laa) = pe_large_address_aware(&path) else
        {
            continue;
        };
        let detail = if is_laa
        {
            "large-address-aware".to_string()
        }
        else
        {
            laa.missing_detail.clone()
        };
        checks.push(BootstrapCheck {
            id: laa.id.clone(),
            label: laa.label.clone(),
            path: laa.path.clone(),
            required: false,
            present: is_laa,
            ok: is_laa,
            detail,
        });
    }
    return finish_bootstrap_report(game_root, checks);
}

fn check_condition_holds(
    game_root: &Path,
    check: &crate::capabilities::package_store::BootstrapCheckSpec,
) -> bool
{
    let Some(path) = check.required_when_path.as_deref() else
    {
        return true;
    };
    let Some(contains) = check.required_when_contains.as_deref() else
    {
        return true;
    };
    return fs::read_to_string(game_root.join(path))
        .map(|text| {
            text.to_ascii_lowercase()
                .contains(&contains.to_ascii_lowercase())
        })
        .unwrap_or(false);
}

fn finish_bootstrap_report(game_root: &Path, checks: Vec<BootstrapCheck>) -> BootstrapReport
{
    let errors = checks
        .iter()
        .filter(|check| check.required && !check.ok)
        .count();
    let warnings = checks
        .iter()
        .filter(|check| !check.required && !check.ok)
        .count();
    return BootstrapReport {
        version: 1,
        game_root: game_root.display().to_string(),
        checks,
        errors,
        warnings,
    };
}

/// Persist the observed sizes/hashes of present components as the local
/// known-good baseline. Explicit and local; never used as publisher trust.
pub(crate) fn learn_bootstrap_baseline(game_root: &Path) -> Result<PathBuf, AppError>
{
    let report = collect_bootstrap_report(game_root);
    let mut observations = Vec::new();
    for check in report.checks.iter().filter(|check| check.present)
    {
        let path = game_root.join(&check.path);
        if !path.is_file()
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        observations.push(serde_json::json!({
            "id": check.id,
            "path": check.path,
            "bytes": metadata.len(),
            "sha256": sha256_file(&path)?,
        }));
    }
    let path = state_directory(game_root).join("bootstrap-observed.json");
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "version": 1,
        "observations": observations,
    }))
    .map_err(|err| AppError::Tool(format!("serialize bootstrap baseline: {err}")))?;
    fs::write(&path, format!("{text}\n"))?;
    return Ok(path);
}

#[cfg(test)]
mod tests;
