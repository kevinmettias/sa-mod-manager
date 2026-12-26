// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
// domain-terms: gta, gta3, gta4, gta5, gtaiv, gtasa, gtav, gtasasf, grand theft auto, grandtheftautosanandreas, san andreas, sanandreas, modloader, mod-loader, mod loader, cleo, cleo4, cleo5, rage-iv, rage-v, volition, saints-row, saints row, saintsrow, sr2, sr3, eflc, tlad, tbogt, rockstar, vice city, vicecity
// domain-terms-exempt: crates/sa-mod-manager-builtin-codecs/
// domain-terms-exempt: crates/sa-mod-manager-cleo-
// domain-terms-exempt: crates/sa-mod-manager-game-
// domain-terms-exempt: crates/sa-mod-manager-gta-
// domain-terms-exempt: crates/sa-mod-manager-modloader-ini/
// domain-terms-exempt: crates/sa-mod-manager-volition-codecs/
// domain-terms-exempt: crates/sa-mod-manager-wasm-codec-guest/
// domain-terms-exempt: src/cli/usage_text.rs
// domain-terms-exempt: src/workspace/game/cleo_runtime.rs
// domain-terms-exempt: src/workspace/game/infrastructure_checklist.rs
// domain-terms-exempt: src/workspace/game/script_inventory.rs
// domain-terms-exempt: src/workspace/sa_save/layout_parity.rs
// domain-terms-exempt: src/workspace/modloader_priority.rs
// domain-terms-exempt: src/planning/content/modloader/
// domain-terms-exempt: src/planning/run/modloader/
// dispatch-table-exempt: crates/sa-mod-manager-builtin-codecs/
// dispatch-table-exempt: crates/sa-mod-manager-cleo-
// dispatch-table-exempt: crates/sa-mod-manager-game-
// dispatch-table-exempt: crates/sa-mod-manager-gta-
// dispatch-table-exempt: crates/sa-mod-manager-modloader-ini/
// dispatch-table-exempt: crates/sa-mod-manager-volition-codecs/
// dispatch-table-exempt: crates/sa-mod-manager-wasm-codec-guest/
// dispatch-table-exempt: src/cli/
/// CLEO script extensions (no leading dot) declared by loaded packages'
/// component rules for the `cleo` component.
pub(crate) fn script_extensions() -> Vec<String>
{
    let mut extensions = Vec::new();
    for rule in crate::settings::component_rules()
    {
        if rule.role.as_deref() != Some("script")
        {
            continue;
        }
        for suffix in &rule.suffixes
        {
            if let Some(extension) = suffix.strip_prefix('.')
            {
                let lower = extension.to_ascii_lowercase();
                if !lower.is_empty() && !extensions.contains(&lower)
                {
                    extensions.push(lower);
                }
            }
        }
    }
    extensions.sort();
    return extensions;
}

/// Whether a lowercased path ends in a package-declared CLEO script extension
/// (with its dot), e.g. `speedo.cs4`. Matches only a real extension boundary,
/// so `discs` is not a hit.
pub(crate) fn has_script_extension(lower: &str) -> bool
{
    return has_component_role_extension("script", lower);
}

/// Whether a lowercased path ends in a package-declared CLEO plugin module
/// extension (for example `.cleo`).
pub(crate) fn has_script_plugin_extension(lower: &str) -> bool
{
    return has_component_role_extension("script-plugin", lower);
}

fn has_component_role_extension(role: &str, lower: &str) -> bool
{
    // The suffix declarations hold a leading dot, so the text after the last
    // dot is the only candidate.
    let Some((_, extension)) = lower.rsplit_once('.')
    else
    {
        return false;
    };
    return crate::settings::component_rules().iter().any(|rule| {
        rule.role.as_deref() == Some(role)
            && rule.suffixes.iter().any(|suffix| {
                suffix
                    .strip_prefix('.')
                    .is_some_and(|declared| declared.eq_ignore_ascii_case(extension))
            })
    });
}

/// Whether text mentions a suffix a loaded package's component rule declares
/// (for example `.asi` from the ASI or `.fxt` from the CLEO-text rule).
pub(crate) fn component_suffix_mentioned(lower: &str, role: &str) -> bool
{
    for rule in crate::settings::component_rules()
    {
        if rule.role.as_deref() != Some(role)
        {
            continue;
        }
        for suffix in &rule.suffixes
        {
            let suffix = suffix.to_ascii_lowercase();
            if !suffix.is_empty() && lower.contains(suffix.as_str())
            {
                return true;
            }
        }
    }
    return false;
}

/// Folder-name words loaded packages' component rules declare for ModLoader
/// content, lowercased and stripped of path separators. They recognise the
/// parts of an unpacked archive and of a readme; where a game's loader reads
/// its mods from is `planning::LoaderFolders`.
pub(crate) fn loader_component_words() -> Vec<String>
{
    let mut words = Vec::new();
    for rule in crate::settings::component_rules()
    {
        if !matches!(rule.role.as_deref(), Some("loader" | "loader-content"))
        {
            continue;
        }
        for contained in &rule.contains
        {
            let word = contained.trim_matches('/').to_ascii_lowercase();
            if !word.is_empty() && !word.contains('/') && !words.contains(&word)
            {
                words.push(word);
            }
        }
    }
    return words;
}

/// Whether a folder in an archive has one of the package-declared ModLoader
/// folder words for its name.
pub(crate) fn is_loader_folder_word(part: &str) -> bool
{
    let lower = part.to_ascii_lowercase();
    return loader_component_words()
        .iter()
        .any(|word| lower == *word);
}

/// Folder-name words loaded packages' component rules declare for plain CLEO
/// content, lowercased and stripped of path separators.
pub(crate) fn script_component_words() -> Vec<String>
{
    let mut words = Vec::new();
    for rule in crate::settings::component_rules()
    {
        if rule.role.as_deref() != Some("script")
        {
            continue;
        }
        for contained in &rule.contains
        {
            let word = contained.trim_matches('/').to_ascii_lowercase();
            if !word.is_empty() && !word.contains('/') && !words.contains(&word)
            {
                words.push(word);
            }
        }
    }
    return words;
}

/// Whether a path segment is one of the package-declared CLEO root words.
pub(crate) fn is_script_folder_word(part: &str) -> bool
{
    let lower = part.to_ascii_lowercase();
    return script_component_words()
        .iter()
        .any(|word| lower == *word);
}

/// The loaded packages these predicates answer from. They are asked deep in
/// per-file classification, where no caller holds a package set, so they read
/// the shared snapshot, which follows edits to the package files.
fn loaded_packages() -> crate::capabilities::package_store::PackageSet
{
    return crate::capabilities::package_store::platform_packages().unwrap_or_default();
}

/// Whether a lowercased resource file name is merged by record inside a
/// ModLoader-style mod folder, per the loaded package's compatibility rules.
pub(crate) fn is_package_mergeable_resource_file(name: &str) -> bool
{
    let packages = loaded_packages();
    let rules = packages.resource_merge_rules();
    return rules.mergeable_files.iter().any(|known| known == name)
        || rules
            .mergeable_suffixes
            .iter()
            .any(|suffix| name.ends_with(suffix.as_str()));
}

/// Whether a lowercased loader data file name is read by name from a mod
/// folder without record merging, per the loaded package's rules.
pub(crate) fn is_package_override_only_loader_data(name: &str) -> bool
{
    return loaded_packages()
        .resource_merge_rules()
        .override_only_loader_data
        .iter()
        .any(|known| known == name);
}

/// Whether `name` is a loader/proxy file name a loaded package declares.
/// Compared case-insensitively.
pub(crate) fn is_loader_proxy_file_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return loaded_packages()
        .runtime_names()
        .loaders
        .iter()
        .any(|known| known == &lower);
}

/// Whether `name` is a game executable a loaded package declares. Compared
/// case-insensitively.
pub(crate) fn is_game_executable_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return loaded_packages()
        .runtime_names()
        .executables
        .iter()
        .any(|known| known == &lower);
}

/// Whether `name` is any runtime-layer file (a game executable or loader
/// proxy), built-in or package-declared. Compared case-insensitively.
pub(crate) fn is_runtime_layer_name(name: &str) -> bool
{
    return is_loader_proxy_file_name(name) || is_game_executable_name(name);
}

/// Every game executable name loaded packages declare, lowercased, for
/// process detection.
pub(crate) fn all_game_executable_names() -> Vec<String>
{
    return loaded_packages().runtime_names().executables.clone();
}
