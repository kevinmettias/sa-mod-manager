//! Read-only engine capability inspection.
//!
//! Engine modernization needs facts before opinions: executable bitness,
//! large-address-aware state, Windows subsystem version, image base, and the
//! renderer/loader DLLs actually present. This module reads those without
//! executing or modifying the game.

use crate::prelude::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EngineImage
{
    pub(crate) path: String,
    pub(crate) bytes: u64,
    pub(crate) machine: String,
    pub(crate) is_64_bit: bool,
    pub(crate) large_address_aware: bool,
    pub(crate) subsystem: String,
    pub(crate) subsystem_version: String,
    pub(crate) image_base: String,
    pub(crate) timestamp_unix: u64,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct EngineReport
{
    pub(crate) game_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adapter: Option<String>,
    pub(crate) image: EngineImage,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) renderer_files: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) loader_files: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

fn u16_at(bytes: &[u8], offset: usize) -> Option<u16>
{
    let slice = bytes.get(offset..offset + 2)?;
    return Some(u16::from_le_bytes([slice[0], slice[1]]));
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset + 4)?;
    return Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]));
}

fn u64_at(bytes: &[u8], offset: usize) -> Option<u64>
{
    let slice = bytes.get(offset..offset + 8)?;
    return Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]));
}

fn machine_name(machine: u16) -> String
{
    return match machine
    {
        0x014c => "x86".to_string(),
        0x8664 => "x86-64".to_string(),
        0xaa64 => "arm64".to_string(),
        other => format!("unknown-{other:#06x}"),
    };
}

fn subsystem_name(subsystem: u16) -> String
{
    return match subsystem
    {
        2 => "windows-gui".to_string(),
        3 => "windows-console".to_string(),
        other => format!("subsystem-{other}"),
    };
}

fn inspect_pe(bytes: &[u8], path: &Path, file_bytes: u64) -> Result<EngineImage, AppError>
{
    if bytes.get(..2) != Some(b"MZ")
    {
        return Err(AppError::Usage(format!(
            "{} is not a PE image (no MZ header)",
            path.display()
        )));
    }
    let pe_offset = u32_at(bytes, 0x3c).ok_or_else(|| {
        AppError::Usage(format!("{} has no PE header offset", path.display()))
    })? as usize;
    if bytes.get(pe_offset..pe_offset + 4) != Some(b"PE\0\0")
    {
        return Err(AppError::Usage(format!(
            "{} has no PE signature",
            path.display()
        )));
    }
    let coff = pe_offset + 4;
    let machine = u16_at(bytes, coff).ok_or_else(|| {
        AppError::Usage(format!("{} has a truncated COFF header", path.display()))
    })?;
    let timestamp = u32_at(bytes, coff + 4).unwrap_or(0);
    let characteristics = u16_at(bytes, coff + 18).unwrap_or(0);
    let optional = coff + 20;
    let magic = u16_at(bytes, optional).ok_or_else(|| {
        AppError::Usage(format!("{} has no optional header", path.display()))
    })?;
    let (is_64_bit, image_base) = match magic
    {
        0x10b =>
        {
            let base = u32_at(bytes, optional + 28).unwrap_or(0);
            (false, format!("{base:#010x}"))
        }
        0x20b =>
        {
            let base = u64_at(bytes, optional + 24).unwrap_or(0);
            (true, format!("{base:#018x}"))
        }
        other =>
        {
            return Err(AppError::Usage(format!(
                "{} has unsupported optional-header magic {other:#06x}",
                path.display()
            )));
        }
    };
    let subsystem = u16_at(bytes, optional + 68).unwrap_or(0);
    let major = u16_at(bytes, optional + 48).unwrap_or(0);
    let minor = u16_at(bytes, optional + 50).unwrap_or(0);
    return Ok(EngineImage {
        path: path.display().to_string(),
        bytes: file_bytes,
        machine: machine_name(machine),
        is_64_bit,
        large_address_aware: characteristics & 0x0020 != 0,
        subsystem: subsystem_name(subsystem),
        subsystem_version: format!("{major}.{minor}"),
        image_base,
        timestamp_unix: u64::from(timestamp),
    });
}

const RENDERER_FILES: &[&str] = &[
    "d3d8.dll",
    "d3d9.dll",
    "d3d10.dll",
    "d3d11.dll",
    "d3d12.dll",
    "dxgi.dll",
    "vulkan-1.dll",
    "opengl32.dll",
    "enbseries.ini",
    "ReShade.ini",
];

const LOADER_FILES: &[&str] = &[
    "dinput8.dll",
    "vorbisFile.dll",
    "modloader.asi",
    "CLEO.asi",
    "ScriptHookV.dll",
    "ScriptHook.dll",
];

/// Inspect the installed game's executable and runtime layer files without
/// launching or changing anything.
pub(crate) fn inspect_engine(game_root: &Path) -> Result<EngineReport, AppError>
{
    let executable = game_executable_path(game_root).ok_or_else(|| {
        AppError::Usage(format!(
            "no supported game executable was found under {}",
            game_root.display()
        ))
    })?;
    let bytes = fs::read(&executable)
        .with_context(|| format!("read game executable {}", executable.display()))?;
    let file_bytes = bytes.len() as u64;
    let image = inspect_pe(&bytes, &executable, file_bytes)?;
    let install = discover_install_at(game_root);
    let mut renderer_files = Vec::new();
    let mut loader_files = Vec::new();
    for name in RENDERER_FILES
    {
        if game_root.join(name).is_file()
        {
            renderer_files.push((*name).to_string());
        }
    }
    for name in LOADER_FILES
    {
        if game_root.join(name).is_file()
        {
            loader_files.push((*name).to_string());
        }
    }
    let mut notes = Vec::new();
    if !image.is_64_bit
    {
        notes.push(
            "32-bit image: the address-space ceiling is the primary modernization constraint"
                .to_string(),
        );
        if image.large_address_aware
        {
            notes.push("large-address-aware is set".to_string());
        }
        else
        {
            notes.push("large-address-aware is not set".to_string());
        }
    }
    else
    {
        notes.push("64-bit image: no 32-bit address-space ceiling".to_string());
    }
    if renderer_files.is_empty()
    {
        notes.push("no renderer/proxy DLL or config was recognized".to_string());
    }
    if loader_files.is_empty()
    {
        notes.push("no runtime loader file was recognized".to_string());
    }
    return Ok(EngineReport {
        game_root: game_root.display().to_string(),
        adapter: install.map(|install| install.adapter.as_str().to_string()),
        image,
        renderer_files,
        loader_files,
        notes,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn synthetic_pe(is_64_bit: bool, laa: bool) -> Vec<u8>
    {
        let mut bytes = vec![0u8; 0x400];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        let coff = 0x84;
        bytes[coff..coff + 2]
            .copy_from_slice(&(if is_64_bit { 0x8664u16 } else { 0x014cu16 }).to_le_bytes());
        bytes[coff + 18..coff + 20]
            .copy_from_slice(&(if laa { 0x0020u16 } else { 0u16 }).to_le_bytes());
        let optional = coff + 20;
        if is_64_bit
        {
            bytes[optional..optional + 2].copy_from_slice(&0x20bu16.to_le_bytes());
            bytes[optional + 24..optional + 32]
                .copy_from_slice(&0x140000000u64.to_le_bytes());
        }
        else
        {
            bytes[optional..optional + 2].copy_from_slice(&0x10bu16.to_le_bytes());
            bytes[optional + 28..optional + 32]
                .copy_from_slice(&0x00400000u32.to_le_bytes());
        }
        bytes[optional + 48..optional + 50].copy_from_slice(&5u16.to_le_bytes());
        bytes[optional + 50..optional + 52].copy_from_slice(&1u16.to_le_bytes());
        bytes[optional + 68..optional + 70].copy_from_slice(&2u16.to_le_bytes());
        return bytes;
    }

    #[test]
    fn reads_bitness_laa_and_subsystem()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-engine-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("fixture");
        let path = root.join("gta_sa.exe");
        fs::write(&path, synthetic_pe(false, true)).expect("exe");
        let report = inspect_engine(&root).expect("inspect");
        assert_eq!(report.image.machine, "x86");
        assert!(!report.image.is_64_bit);
        assert!(report.image.large_address_aware);
        assert_eq!(report.image.subsystem, "windows-gui");
        assert_eq!(report.image.subsystem_version, "5.1");
        assert!(
            report
                .notes
                .iter()
                .any(|note| note.contains("32-bit image"))
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
