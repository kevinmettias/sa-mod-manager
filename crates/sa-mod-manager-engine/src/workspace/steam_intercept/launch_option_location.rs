//! Finding and reading one app's `LaunchOptions` value in `localconfig.vdf`, keys compared without case.

use super::{tokenize_vdf, AppError, VdfTokenKind, VdfToken};

pub(crate) fn current_launch_option(text: &str, app_id: &str) -> Option<String>
{
    let location = locate_launch_option(text, app_id).ok()?;
    let (start, end) = location.value?;
    let raw = text.get(start..end)?;
    let tokens = tokenize_vdf(raw).ok()?;
    return tokens.first().map(|token| token.value.clone());
}

#[derive(Default)]
pub(super) struct LaunchOptionLocation
{
    pub(super) value: Option<(usize, usize)>,
    pub(super) property_start: Option<usize>,
    pub(super) app_open: Option<usize>,
    pub(super) apps_close: Option<usize>,
}

/// The VDF path being walked and the location it records into.
pub(super) struct VdfLocationContext<'a>
{
    pub(super) path: &'a mut Vec<String>,
    pub(super) target: &'a [String],
    pub(super) apps_path: &'a [String],
    pub(super) location: &'a mut LaunchOptionLocation,
}

pub(super) fn locate_launch_option(
    text: &str,
    app_id: &str,
) -> Result<LaunchOptionLocation, AppError>
{
    let tokens = tokenize_vdf(text)?;
    let mut location = LaunchOptionLocation::default();
    let mut index = 0;
    let mut root_path: Vec<String> = Vec::new();
    if let Some(root) = tokens.first()
        && root.kind == VdfTokenKind::Str
    {
        root_path.push(root.value.clone());
        index = 1;
    }
    let base = [
        "UserLocalConfigStore",
        "Software",
        "Valve",
        "Steam",
        "apps",
    ];
    let target: Vec<String> = base
        .iter()
        .map(|part| part.to_string())
        .chain(std::iter::once(app_id.to_string()))
        .collect();
    let apps_path: Vec<String> = base.iter().map(|part| part.to_string()).collect();
    parse_vdf_object(
        &tokens,
        &mut index,
        VdfLocationContext {
            path: &mut root_path,
            target: &target,
            apps_path: &apps_path,
            location: &mut location,
        },
    )?;
    return Ok(location);
}

pub(super) fn parse_vdf_object(
    tokens: &[VdfToken],
    index: &mut usize,
    context: VdfLocationContext<'_>,
) -> Result<(), AppError>
{
    let VdfLocationContext {
        path,
        target,
        apps_path,
        location,
    } = context;
    let Some(open) = tokens.get(*index) else {
        return Err(AppError::Usage("truncated Steam config".to_string()));
    };
    if open.kind != VdfTokenKind::Open
    {
        return Err(AppError::Usage(format!(
            "expected `{{` in Steam config near byte {}",
            open.start
        )));
    }
    *index = index.saturating_add(1);
    while let Some(token) = tokens.get(*index)
    {
        if token.kind == VdfTokenKind::Close
        {
            if is_same_key_path(path, apps_path)
            {
                location.apps_close = Some(token.start);
            }
            *index = index.saturating_add(1);
            return Ok(());
        }
        if token.kind != VdfTokenKind::Str && token.kind != VdfTokenKind::Bare
        {
            return Err(AppError::Usage(format!(
                "unexpected token in Steam config near byte {}",
                token.start
            )));
        }
        let key = token.value.clone();
        *index = index.saturating_add(1);
        let Some(next) = tokens.get(*index) else {
            return Err(AppError::Usage("truncated Steam config".to_string()));
        };
        if next.kind == VdfTokenKind::Open
        {
            path.push(key);
            if is_same_key_path(path, target)
            {
                location.app_open = Some(next.start);
            }
            parse_vdf_object(
                tokens,
                index,
                VdfLocationContext {
                    path,
                    target,
                    apps_path,
                    location,
                },
            )?;
            path.pop();
            continue;
        }
        if next.kind == VdfTokenKind::Str || next.kind == VdfTokenKind::Bare
        {
            if is_same_key_path(path, target) && key.eq_ignore_ascii_case("LaunchOptions")
            {
                let key_start = token.start;
                location.value = Some((next.start, next.end));
                location.property_start = Some(key_start);
            }
            *index = index.saturating_add(1);
            continue;
        }
        return Err(AppError::Usage(format!(
            "unexpected token in Steam config near byte {}",
            next.start
        )));
    }
    return Err(AppError::Usage("truncated Steam config object".to_string()));
}

/// Whether two VDF key paths name the same object: Steam reads its keys
/// without regard to case (`apps` and `Apps` are one section).
pub(super) fn is_same_key_path(path: &[String], other: &[String]) -> bool
{
    return path.len() == other.len() && path.iter().zip(other).all(|(left, right)| left.eq_ignore_ascii_case(right));
}
