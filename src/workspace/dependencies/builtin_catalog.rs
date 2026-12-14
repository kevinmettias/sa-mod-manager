//! The built-in, detection-only catalog of San Andreas runtimes; it carries no download sources.

use super::Dependency;

/// Built-in detection-only catalog. No URLs are baked in: a source must come
/// from the user catalog (`dependency_catalog`), because guessing download links
/// for third-party mods is not something the manager should do.
pub(crate) fn builtin_dependencies() -> Vec<Dependency>
{
    return vec![
        Dependency {
            id: "cleo-plus".to_string(),
            name: "CLEO+ (SA)".to_string(),
            files: vec!["CLEO.asi".to_string()],
            folders: vec!["CLEO".to_string()],
            optional: false,
            required_by: vec!["most CLEO script mods".to_string()],
            url: None,
            sha256: None,
            notes: "CLEO runtime and its script folder".to_string(),
        },
        Dependency {
            id: "open-limit-adjuster".to_string(),
            name: "Open Limit Adjuster".to_string(),
            files: vec![
                "OpenLimitAdjuster.asi".to_string(),
                "III.VC.SA.LimitAdjuster.asi".to_string(),
                "$fastman92limitAdjuster.asi".to_string(),
            ],
            folders: Vec::new(),
            optional: false,
            required_by: vec!["large texture/model packs (RoSA, HD packs)".to_string()],
            url: None,
            sha256: None,
            notes: String::new(),
        },
        Dependency {
            id: "pedfuncs".to_string(),
            name: "PedFuncs".to_string(),
            files: vec!["PedFuncs.asi".to_string()],
            folders: Vec::new(),
            optional: false,
            required_by: vec!["ESRGAN Original Peds Vary".to_string()],
            url: None,
            sha256: None,
            notes: "Required by upgraded ped models".to_string(),
        },
        Dependency {
            id: "earshot".to_string(),
            name: "EarShot / OpenAL".to_string(),
            files: vec!["EarShot.asi".to_string(), "OpenAL32.dll".to_string()],
            folders: Vec::new(),
            optional: true,
            required_by: vec!["EarShot weapon audio".to_string()],
            url: None,
            sha256: None,
            notes: "Root-level ASI plus OpenAL runtime".to_string(),
        },
        Dependency {
            id: "skygfx".to_string(),
            name: "SkyGfx".to_string(),
            files: vec!["skygfx.asi".to_string()],
            folders: Vec::new(),
            optional: true,
            required_by: vec!["graphics/ENB-style presets".to_string()],
            url: None,
            sha256: None,
            notes: String::new(),
        },
        Dependency {
            id: "essentials".to_string(),
            name: "Essentials pack".to_string(),
            files: Vec::new(),
            folders: vec![
                "modloader/_ESSENTIALS".to_string(),
                "_ESSENTIALS".to_string(),
            ],
            optional: false,
            required_by: vec!["many SA mod sets".to_string()],
            url: None,
            sha256: None,
            notes: String::new(),
        },
        Dependency {
            id: "rosa-evolved".to_string(),
            name: "RoSA Project Evolved".to_string(),
            files: Vec::new(),
            folders: vec!["modloader/RoSA Project Evolved".to_string()],
            optional: true,
            required_by: vec!["RoSA-adapted fixes and textures".to_string()],
            url: None,
            sha256: None,
            notes: String::new(),
        },
    ];
}
