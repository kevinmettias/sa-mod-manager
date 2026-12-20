// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

fn string_list(items: &[&str]) -> Vec<String>
{
    return items.iter().map(|item| item.to_string()).collect();
}

/// The compiled parity table of CLEO script extensions, kept only for the
/// bundled `component-recognition` package test oracle.
#[cfg(test)]
pub(crate) const CLEO_SCRIPT_EXTENSIONS: [&str; 3] = ["cs", "cs4", "cs3"];

/// CLEO script extensions (no leading dot) declared by loaded packages'
/// component rules for the `cleo` component.
pub(crate) fn cleo_script_extensions() -> Vec<String>
{
    let mut extensions = Vec::new();
    for rule in crate::settings::component_rules()
    {
        if rule.component != Component::CLEO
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
pub(crate) fn has_cleo_script_extension(lower: &str) -> bool
{
    return has_component_extension(Component::CLEO, lower);
}

/// Whether a lowercased path ends in a package-declared CLEO plugin module
/// extension (for example `.cleo`).
pub(crate) fn has_cleo_plugin_extension(lower: &str) -> bool
{
    return has_component_extension(Component::CLEO_PLUGIN, lower);
}

fn has_component_extension(component: Component, lower: &str) -> bool
{
    // The suffix declarations hold a leading dot, so the text after the last
    // dot is the only candidate.
    let Some((_, extension)) = lower.rsplit_once('.')
    else
    {
        return false;
    };
    return crate::settings::component_rules().iter().any(|rule| {
        rule.component == component
            && rule.suffixes.iter().any(|suffix| {
                suffix
                    .strip_prefix('.')
                    .is_some_and(|declared| declared.eq_ignore_ascii_case(extension))
            })
    });
}

/// The compiled CLEO script suffixes, kept only for the parity oracle rules.
#[cfg(test)]
pub(crate) fn cleo_script_suffixes() -> Vec<String>
{
    return CLEO_SCRIPT_EXTENSIONS
        .iter()
        .map(|ext| format!(".{ext}"))
        .collect();
}

/// The legacy compiled loader/proxy names, kept only as the parity oracle for
/// the bundled `runtime-loaders` package. Production recognizers read package
/// discovery data.
#[cfg(test)]
pub(crate) fn loader_proxy_file_names() -> &'static [&'static str]
{
    return &[
        "modloader.asi",
        "vorbisfile.dll",
        "vorbishooked.dll",
        "dinput8.dll",
        "dinput.dll",
        "dxwrapper.dll",
        "dsound.dll",
        "version.dll",
        "winmm.dll",
        "d3d8.dll",
        "d3d9.dll",
        // The Vulkan runtime a d3d9 proxy loads from the game root (Fusion
        // Fix and DXVK builds for GTA IV ship it beside their d3d9.dll).
        "vulkan.dll",
        "d3d11.dll",
        // ReShade's proxy for DirectX 10-12 games (GTA V and its Enhanced
        // edition, Saints Row: The Third Remastered).
        "dxgi.dll",
        "ddraw.dll",
        "binkw32.dll",
        "bink2w64.dll",
        "msacm32.dll",
        "mss32.dll",
        "xliveless.dll",
        // The Games for Windows Live library classic GTA IV loads, which
        // XLiveLess (and some ASI loaders) replace under the same name.
        "xlive.dll",
    ];
}

/// Executable and loader names contributed by loaded packages' `discovery`
/// capabilities. Loaded once per process; adding a package takes effect on
/// the next run of the manager.
fn package_runtime_names() -> &'static (Vec<String>, Vec<String>)
{
    static NAMES: std::sync::OnceLock<(Vec<String>, Vec<String>)> = std::sync::OnceLock::new();
    return NAMES.get_or_init(|| {
        let mut executables = Vec::new();
        let mut loaders = Vec::new();
        let Ok(roots) = crate::capabilities::platform_package_roots() else
        {
            return (executables, loaders);
        };
        let Ok(packages) = crate::capabilities::load_packages(&roots) else
        {
            return (executables, loaders);
        };
        for record in packages.records()
        {
            let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            let Some(discovery) = &package.discovery else
            {
                continue;
            };
            for executable in &discovery.executables
            {
                executables.push(executable.to_ascii_lowercase());
            }
            for loader in &discovery.loaders
            {
                loaders.push(loader.to_ascii_lowercase());
            }
        }
        executables.sort();
        executables.dedup();
        loaders.sort();
        loaders.dedup();
        return (executables, loaders);
    });
}

type PackageMergeRules = (Vec<String>, Vec<String>, Vec<String>);

fn package_merge_rules() -> &'static PackageMergeRules
{
    static RULES: std::sync::OnceLock<PackageMergeRules> = std::sync::OnceLock::new();
    return RULES.get_or_init(|| {
        let mut mergeable_files = Vec::new();
        let mut mergeable_suffixes = Vec::new();
        let mut override_only = Vec::new();
        let Ok(roots) = crate::capabilities::platform_package_roots() else
        {
            return (mergeable_files, mergeable_suffixes, override_only);
        };
        let Ok(packages) = crate::capabilities::load_packages(&roots) else
        {
            return (mergeable_files, mergeable_suffixes, override_only);
        };
        for record in packages.records()
        {
            let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            let Some(compatibility) = &package.compatibility else
            {
                continue;
            };
            for name in &compatibility.content.mergeable_files
            {
                if !mergeable_files.contains(name)
                {
                    mergeable_files.push(name.clone());
                }
            }
            for suffix in &compatibility.content.mergeable_suffixes
            {
                if !mergeable_suffixes.contains(suffix)
                {
                    mergeable_suffixes.push(suffix.clone());
                }
            }
            for name in &compatibility.content.override_only_loader_data
            {
                if !override_only.contains(name)
                {
                    override_only.push(name.clone());
                }
            }
        }
        return (mergeable_files, mergeable_suffixes, override_only);
    });
}

/// Whether a lowercased resource file name is merged by record inside a
/// ModLoader-style mod folder, per the loaded package's compatibility rules.
pub(crate) fn is_package_mergeable_resource_file(name: &str) -> bool
{
    let (files, suffixes, _) = package_merge_rules();
    return files.iter().any(|known| known == name)
        || suffixes.iter().any(|suffix| name.ends_with(suffix.as_str()));
}

/// Whether a lowercased loader data file name is read by name from a mod
/// folder without record merging, per the loaded package's rules.
pub(crate) fn is_package_override_only_loader_data(name: &str) -> bool
{
    let (_, _, override_only) = package_merge_rules();
    return override_only.iter().any(|known| known == name);
}

/// Whether `name` is a loader/proxy file name a loaded package declares.
/// Compared case-insensitively.
pub(crate) fn is_loader_proxy_file_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return package_runtime_names().1.iter().any(|known| known == &lower);
}

/// Whether `name` is a game executable a loaded package declares. Compared
/// case-insensitively.
pub(crate) fn is_game_executable_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return package_runtime_names().0.iter().any(|known| known == &lower);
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
    return package_runtime_names().0.clone();
}

/// The legacy compiled game-executable and launcher names, kept only as the
/// parity oracle for bundled package discovery data.
#[cfg(test)]
pub(crate) fn game_executable_names() -> &'static [&'static str]
{
    return &[
        "gta_sa.exe",
        "gta-sa.exe",
        "gtaiv.exe",
        "eflc.exe",
        "playgtaiv.exe",
        "gta5.exe",
        "gta5_enhanced.exe",
        "playgtav.exe",
        "sr2_pc.exe",
        "sr3_pc.exe",
        "saintsrowthethird.exe",
        "saintsrowthethird_dx11.exe",
        // The launcher Saints Row: The Third ships and the adapter launches.
        "game_launcher.exe",
        "srttr.exe",
    ];
}

/// The legacy compiled direct-game program names, kept only for the handoff
/// test oracle. Production launch classification reads package `launch.toml`.
#[cfg(test)]
pub(crate) fn direct_game_program_names() -> &'static [&'static str]
{
    return &[
        "gta_sa.exe",
        "gta-sa.exe",
        "sr2_pc.exe",
        "sr3_pc.exe",
        "saintsrowthethird.exe",
        "saintsrowthethird_dx11.exe",
        "srttr.exe",
    ];
}

/// The legacy compiled store-launcher table, kept only for the package-data
/// parity test.
#[cfg(test)]
pub(crate) fn platform_launcher_programs() -> &'static [(&'static str, &'static str)]
{
    return &[
        ("launcher.exe", r"\rockstar games\launcher\"),
        ("launcherpatcher.exe", r"\rockstar games\launcher\"),
    ];
}

/// The legacy compiled store-launcher handoff game names, kept only for the
/// package-data parity test.
#[cfg(test)]
pub(crate) fn platform_launcher_game_programs() -> &'static [&'static str]
{
    return &["gtaiv.exe", "eflc.exe", "playgtaiv.exe", "gta5.exe", "gta5_enhanced.exe", "playgtav.exe"];
}

/// The legacy compiled component-classification rules, kept only as the
/// parity oracle for the bundled `component-recognition` package. Production
/// recognition rules come from loaded packages.
#[cfg(test)]
pub(crate) fn builtin_component_rules() -> Vec<ComponentRule>
{
    return vec![
        ComponentRule {
            component: Component::MODLOADER,
            contains: string_list(&["modloader"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            // CLEO5 plugin modules load from CLEO/cleo_plugins/, so they must be
            // routed there rather than dropped in the CLEO script folder.
            component: Component::CLEO_PLUGIN,
            contains: string_list(&["cleo_plugins"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".cleo"]),
        },
        ComponentRule {
            component: Component::CLEO_TEXT,
            contains: string_list(&["cleo_text"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".fxt"]),
        },
        ComponentRule {
            // Shared script modules reached via the `modules:` path prefix.
            component: Component::CLEO_MODULES,
            contains: string_list(&["cleo_modules"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            // Runtime-generated per-script save data; a mod shipping it is unusual.
            component: Component::CLEO_SAVES,
            contains: string_list(&["cleo_saves"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            // .cs = CLEO5, .cs4 = CLEO4 compat mode, .cs3 = CLEO3 compat mode.
            component: Component::CLEO,
            contains: string_list(&["cleo"]),
            prefixes: string_list(&[]),
            suffixes: cleo_script_suffixes(),
        },
        ComponentRule {
            component: Component::ASI,
            contains: string_list(&[]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".asi"]),
        },
        ComponentRule {
            // GTA IV ScriptHookDotNet scripts (`MyScript.net.dll`) load from the
            // game's scripts/ folder, not from beside the executable.
            component: Component::SCRIPTS,
            contains: string_list(&[]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".net.dll"]),
        },
        ComponentRule {
            component: Component::IMG_REPLACEMENT,
            contains: string_list(&["gta3.img"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".dff", ".txd"]),
        },
        ComponentRule {
            component: Component::DATA,
            contains: string_list(&["/data/"]),
            prefixes: string_list(&["data/"]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            component: Component::MODELS,
            contains: string_list(&["/models/"]),
            prefixes: string_list(&["models/"]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            component: Component::TEXT,
            contains: string_list(&["/text/"]),
            prefixes: string_list(&["text/"]),
            suffixes: string_list(&[".gxt"]),
        },
        ComponentRule {
            component: Component::ANIM,
            contains: string_list(&["/anim/"]),
            prefixes: string_list(&["anim/"]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            component: Component::AUDIO,
            contains: string_list(&["/audio/"]),
            prefixes: string_list(&["audio/"]),
            suffixes: string_list(&[]),
        },
    ];
}

/// The legacy compiled context/compatibility hint rules, kept only as the
/// parity oracle for the bundled `context-rules` package.
/// The legacy compiled context-rule table, kept only as the parity oracle for
/// the bundled `context-rules` package. Production context rules come from
/// loaded packages.
#[cfg(test)]
pub(crate) fn builtin_context_rules() -> Vec<ContextRule>
{
    return vec![
        ContextRule {
            aliases: string_list(&["rosa"]),
            hint: "RoSA compatibility path likely matters".to_string(),
        },
        ContextRule {
            aliases: string_list(&["proper fixes"]),
            hint: "Proper Fixes can have RoSA-specific variants".to_string(),
        },
        ContextRule {
            aliases: string_list(&["open limit adjuster"]),
            hint: "Limit adjuster should be installed before large model/IMG packs".to_string(),
        },
        ContextRule {
            aliases: string_list(&["improvedstreaming", "improved streaming"]),
            hint: "Streaming settings should match texture/model pack size".to_string(),
        },
        ContextRule {
            aliases: string_list(&["sky gfx", "skygfx", "enb"]),
            hint: "Graphics pipeline mod; ENB/SkyGfx/DirectX presets may conflict".to_string(),
        },
        ContextRule {
            aliases: string_list(&["cleo+"]),
            hint: "Requires CLEO and CLEO+ runtime".to_string(),
        },
        ContextRule {
            aliases: string_list(&["save"]),
            hint: "Savegame package; should target user documents, not game root".to_string(),
        },
        ContextRule {
            aliases: string_list(&["gta_sa.exe"]),
            hint: "Executable replacement requires explicit bootstrap approval".to_string(),
        },
    ];
}
