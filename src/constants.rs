// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

fn string_list(items: &[&str]) -> Vec<String>
{
    return items.iter().map(|item| item.to_string()).collect();
}

/// CLEO script extensions (no leading dot), the single source of truth shared by
/// detection, classification, the runtime inventory, and the content viewer so
/// they can never drift apart. These are the only script extensions the CLEO5
/// engine recognizes: `.cs` (CLEO5), `.cs4` (CLEO4 compatibility mode), `.cs3`
/// (CLEO3 compatibility mode). There is no `.cs5`. Plugin modules (`.cleo`) and
/// text (`.fxt`) are deliberately not here — they are their own subsystems.
pub(crate) const CLEO_SCRIPT_EXTENSIONS: [&str; 3] = ["cs", "cs4", "cs3"];

/// Whether a lowercased path ends in a CLEO script extension (with its dot), e.g.
/// `speedo.cs4`. Matches only a real extension boundary, so `discs` is not a hit.
pub(crate) fn has_cleo_script_extension(lower: &str) -> bool
{
    // The extensions hold no dot, so the text after the last dot is the only
    // candidate.
    let Some((_, extension)) = lower.rsplit_once('.')
    else
    {
        return false;
    };
    return CLEO_SCRIPT_EXTENSIONS.iter().any(|ext| extension.eq_ignore_ascii_case(ext));
}

/// The CLEO script extensions as dotted suffixes (`.cs`, `.cs4`, …), for building
/// classification rules that match on suffix string_list.
pub(crate) fn cleo_script_suffixes() -> Vec<String>
{
    return CLEO_SCRIPT_EXTENSIONS
        .iter()
        .map(|ext| format!(".{ext}"))
        .collect();
}

/// File names that ARE the runtime layer (a DLL proxy shim the executable
/// loads, or the ModLoader ASI itself, which an ASI loader must load from the
/// game root before `modloader/` exists) rather than mod content. They belong
/// at the game root and are installed only as an explicit bootstrap step,
/// never as ordinary mod files. Compared case-insensitively against the file
/// name.
pub(crate) fn loader_proxy_file_names() -> &'static [&'static str]
{
    return &[
        "modloader.asi",
        "vorbisfile.dll",
        "vorbishooked.dll",
        "dinput8.dll",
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

/// Whether `name` is a loader/proxy file name: a built-in one or one a loaded
/// package declares. Compared case-insensitively.
pub(crate) fn is_loader_proxy_file_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return loader_proxy_file_names()
        .iter()
        .any(|known| *known == lower)
        || package_runtime_names().1.iter().any(|known| known == &lower);
}

/// Whether `name` is a game executable: a built-in one or one a loaded
/// package declares. Compared case-insensitively.
pub(crate) fn is_game_executable_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return game_executable_names()
        .iter()
        .any(|known| *known == lower)
        || package_runtime_names().0.iter().any(|known| known == &lower);
}

/// Whether `name` is any runtime-layer file (a game executable or loader
/// proxy), built-in or package-declared. Compared case-insensitively.
pub(crate) fn is_runtime_layer_name(name: &str) -> bool
{
    return is_loader_proxy_file_name(name) || is_game_executable_name(name);
}

/// Every game executable name, built-in and package-declared, lowercased, for
/// process detection.
pub(crate) fn all_game_executable_names() -> Vec<String>
{
    let mut names: Vec<String> = game_executable_names()
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    names.extend(package_runtime_names().0.iter().cloned());
    names.sort();
    names.dedup();
    return names;
}

/// Game executables and the launchers the manager starts them through, which
/// a package must never overwrite through an ordinary copy: replacing one is
/// a bootstrap action, not mod content. Every executable a game adapter
/// recognises belongs here.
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

/// The game programs that play the game themselves, with no launcher in front
/// of them: a launch of one of these hands off only when Steam restarts it.
/// GTA IV and GTA V programs stay out: their launchers and the Rockstar
/// launcher sign in first and can take a minute before the game appears.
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

/// Store launchers a game hands itself to, by program name and the folder that
/// tells the program apart from any other of that name: the Rockstar Games
/// Launcher signs in, syncs cloud saves and can stop on a dialog (a cloud-save
/// conflict, an update) for as long as the player takes, before it starts
/// GTA IV or GTA V.
pub(crate) fn platform_launcher_programs() -> &'static [(&'static str, &'static str)]
{
    return &[
        ("launcher.exe", r"\rockstar games\launcher\"),
        ("launcherpatcher.exe", r"\rockstar games\launcher\"),
    ];
}

/// The game programs that hand themselves to the store launcher above: only a
/// launch of one of them waits on that launcher. A San Andreas launch held
/// for a Rockstar launcher the player had just opened for GTA IV.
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
            component: Component::ModLoader,
            contains: string_list(&["modloader"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            // CLEO5 plugin modules load from CLEO/cleo_plugins/, so they must be
            // routed there rather than dropped in the CLEO script folder.
            component: Component::CleoPlugin,
            contains: string_list(&["cleo_plugins"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".cleo"]),
        },
        ComponentRule {
            component: Component::CleoText,
            contains: string_list(&["cleo_text"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".fxt"]),
        },
        ComponentRule {
            // Shared script modules reached via the `modules:` path prefix.
            component: Component::CleoModules,
            contains: string_list(&["cleo_modules"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            // Runtime-generated per-script save data; a mod shipping it is unusual.
            component: Component::CleoSaves,
            contains: string_list(&["cleo_saves"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            // .cs = CLEO5, .cs4 = CLEO4 compat mode, .cs3 = CLEO3 compat mode.
            component: Component::Cleo,
            contains: string_list(&["cleo"]),
            prefixes: string_list(&[]),
            suffixes: cleo_script_suffixes(),
        },
        ComponentRule {
            component: Component::Asi,
            contains: string_list(&[]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".asi"]),
        },
        ComponentRule {
            // GTA IV ScriptHookDotNet scripts (`MyScript.net.dll`) load from the
            // game's scripts/ folder, not from beside the executable.
            component: Component::Scripts,
            contains: string_list(&[]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".net.dll"]),
        },
        ComponentRule {
            component: Component::ImgReplacement,
            contains: string_list(&["gta3.img"]),
            prefixes: string_list(&[]),
            suffixes: string_list(&[".dff", ".txd"]),
        },
        ComponentRule {
            component: Component::Data,
            contains: string_list(&["/data/"]),
            prefixes: string_list(&["data/"]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            component: Component::Models,
            contains: string_list(&["/models/"]),
            prefixes: string_list(&["models/"]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            component: Component::Text,
            contains: string_list(&["/text/"]),
            prefixes: string_list(&["text/"]),
            suffixes: string_list(&[".gxt"]),
        },
        ComponentRule {
            component: Component::Anim,
            contains: string_list(&["/anim/"]),
            prefixes: string_list(&["anim/"]),
            suffixes: string_list(&[]),
        },
        ComponentRule {
            component: Component::Audio,
            contains: string_list(&["/audio/"]),
            prefixes: string_list(&["audio/"]),
            suffixes: string_list(&[]),
        },
    ];
}

/// The built-in context/compatibility hint rules. Extended by the config file.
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
