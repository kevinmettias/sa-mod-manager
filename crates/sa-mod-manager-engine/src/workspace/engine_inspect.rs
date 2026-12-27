//! Read-only engine capability inspection.
//!
//! Engine modernization needs facts before opinions: executable bitness,
//! large-address-aware state, Windows subsystem version, image base, and the
//! renderer/loader DLLs actually present. This module reads those without
//! executing or modifying the game.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

const U16_BYTES: usize = 2;
const U32_BYTES: usize = 4;
const U64_BYTES: usize = 8;
/// The DOS header points at the PE header from this offset.
const PE_HEADER_OFFSET_AT: usize = 0x3c;
/// COFF fields, relative to the PE signature.
const COFF_TIMESTAMP_AT: usize = 4;
const COFF_CHARACTERISTICS_AT: usize = 18;
const COFF_OPTIONAL_AT: usize = 20;
const PE32_MAGIC: u16 = 0x10b;
const PE32_PLUS_MAGIC: u16 = 0x20b;
const PE32_IMAGE_BASE_AT: usize = 28;
const PE32_PLUS_IMAGE_BASE_AT: usize = 24;
const OPTIONAL_MAJOR_LINKER_AT: usize = 48;
const OPTIONAL_MINOR_LINKER_AT: usize = 50;
const OPTIONAL_SUBSYSTEM_AT: usize = 68;
/// The COFF characteristics bit marking a large-address-aware image.
const CHARACTERISTICS_LARGE_ADDRESS_AWARE: u16 = 0x0020;
const MACHINE_X86: u16 = 0x014c;
const MACHINE_X86_64: u16 = 0x8664;
const MACHINE_ARM64: u16 = 0xaa64;
const SUBSYSTEM_WINDOWS_GUI: u16 = 2;
const SUBSYSTEM_WINDOWS_CONSOLE: u16 = 3;

#[derive(Clone, Debug, Serialize)]
pub struct EngineImage
{
    pub path: String,
    pub bytes: u64,
    pub machine: String,
    pub is_64_bit: bool,
    pub large_address_aware: bool,
    pub subsystem: String,
    pub subsystem_version: String,
    pub image_base: String,
    pub(crate) timestamp_unix: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct EngineReport
{
    pub game_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapter: Option<String>,
    pub image: EngineImage,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub renderer_files: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub loader_files: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// Inspect the installed game's executable and runtime layer files without
/// launching or changing anything.
pub fn inspect_engine(game_root: &Path) -> Result<EngineReport, AppError>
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
    let context = crate::game::GameContext::resolve(game_root);
    let mut renderer_files: Vec<String> = Vec::new();
    let mut loader_files: Vec<String> = Vec::new();
    let overlay_files = crate::capabilities::vocabulary::graphics_overlays()
        .iter()
        .flat_map(|overlay| return overlay.settings_files.iter().map(String::as_str));
    for name in RENDERER_FILES.iter().copied().chain(overlay_files)
    {
        if game_root.join(name).is_file()
        {
            renderer_files.push(name.to_string());
        }
    }
    for name in runtime_loader_names(&context)
    {
        let lower = name.to_ascii_lowercase();
        if game_root.join(&name).is_file()
            && !loader_files.iter().any(|known| known.eq_ignore_ascii_case(&lower))
        {
            loader_files.push(name);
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
        adapter: context.game_identity(),
        image,
        renderer_files,
        loader_files,
        notes,
    });
}

fn inspect_pe(bytes: &[u8], path: &Path, file_bytes: u64) -> Result<EngineImage, AppError>
{
    if bytes.get(..U16_BYTES) != Some(b"MZ")
    {
        return Err(AppError::Usage(format!(
            "{} is not a PE image (no MZ header)",
            path.display()
        )));
    }
    let pe_offset = u32_at(bytes, PE_HEADER_OFFSET_AT).ok_or_else(|| {
        AppError::Usage(format!("{} has no PE header offset", path.display()))
    })? as usize;
    // The COFF header follows the signature; its fields, and the optional
    // header's, are read relative to where each header starts.
    let Some(coff) = bytes
        .get(pe_offset..)
        .and_then(|header| header.strip_prefix(b"PE\0\0"))
    else
    {
        return Err(AppError::Usage(format!(
            "{} has no PE signature",
            path.display()
        )));
    };
    let machine = u16_at(coff, 0).ok_or_else(|| {
        AppError::Usage(format!("{} has a truncated COFF header", path.display()))
    })?;
    let timestamp = u32_at(coff, COFF_TIMESTAMP_AT).unwrap_or(0);
    let characteristics = u16_at(coff, COFF_CHARACTERISTICS_AT).unwrap_or(0);
    let optional = coff.get(COFF_OPTIONAL_AT..).unwrap_or_default();
    let magic = u16_at(optional, 0).ok_or_else(|| {
        AppError::Usage(format!("{} has no optional header", path.display()))
    })?;
    let (is_64_bit, image_base) = match magic
    {
        PE32_MAGIC =>
        {
            let base = u32_at(optional, PE32_IMAGE_BASE_AT).unwrap_or(0);
            (false, format!("{base:#010x}"))
        }
        PE32_PLUS_MAGIC =>
        {
            let base = u64_at(optional, PE32_PLUS_IMAGE_BASE_AT).unwrap_or(0);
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
    let subsystem = u16_at(optional, OPTIONAL_SUBSYSTEM_AT).unwrap_or(0);
    let major = u16_at(optional, OPTIONAL_MAJOR_LINKER_AT).unwrap_or(0);
    let minor = u16_at(optional, OPTIONAL_MINOR_LINKER_AT).unwrap_or(0);
    return Ok(EngineImage {
        path: path.display().to_string(),
        bytes: file_bytes,
        machine: machine_name(machine),
        is_64_bit,
        large_address_aware: characteristics & CHARACTERISTICS_LARGE_ADDRESS_AWARE != 0,
        subsystem: subsystem_name(subsystem),
        subsystem_version: format!("{major}.{minor}"),
        image_base,
        timestamp_unix: u64::from(timestamp),
    });
}

pub(super) fn u32_at(bytes: &[u8], offset: usize) -> Option<u32>
{
    let field = bytes.get(offset..)?.first_chunk::<U32_BYTES>()?;
    return Some(u32::from_le_bytes(*field));
}

pub(super) fn u16_at(bytes: &[u8], offset: usize) -> Option<u16>
{
    let field = bytes.get(offset..)?.first_chunk::<U16_BYTES>()?;
    return Some(u16::from_le_bytes(*field));
}

fn u64_at(bytes: &[u8], offset: usize) -> Option<u64>
{
    let field = bytes.get(offset..)?.first_chunk::<U64_BYTES>()?;
    return Some(u64::from_le_bytes(*field));
}

fn machine_name(machine: u16) -> String
{
    return match machine
    {
        MACHINE_X86 => "x86".to_string(),
        MACHINE_X86_64 => "x86-64".to_string(),
        MACHINE_ARM64 => "arm64".to_string(),
        other => format!("unknown-{other:#06x}"),
    };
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
];

/// Runtime loader/proxy names from the loaded packages: discovery loaders,
/// infrastructure loader/runtime hooks and hazard-declared loaders.
fn runtime_loader_names(context: &crate::game::GameContext) -> Vec<String>
{
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        let name = name.trim();
        if name.is_empty()
        {
            return;
        }
        if !names.iter().any(|known| known.eq_ignore_ascii_case(name))
        {
            names.push(name.to_string());
        }
    };
    for name in context.package_loaders()
    {
        add(&name);
    }
    if let Some(spec) = context.infrastructure_spec()
    {
        if let Some(loader) = &spec.loader
        {
            add(&loader.default_path);
            for marker in &loader.markers
            {
                add(marker);
            }
            for provider in &loader.provider_files
            {
                add(provider);
            }
        }
        for runtime in &spec.runtimes
        {
            add(&runtime.library);
        }
        for hook in &spec.script_hooks
        {
            add(hook);
        }
    }
    if let Some(spec) = context.hazards_spec()
    {
        for rule in &spec.rules
        {
            for loader in &rule.loaders
            {
                add(loader);
            }
            for loader in &rule.when_loaders_present
            {
                add(loader);
            }
        }
    }
    return names;
}

fn subsystem_name(subsystem: u16) -> String
{
    return match subsystem
    {
        SUBSYSTEM_WINDOWS_GUI => "windows-gui".to_string(),
        SUBSYSTEM_WINDOWS_CONSOLE => "windows-console".to_string(),
        other => format!("subsystem-{other}"),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the image under judgment is what these name.
    const SAMPLE_IMAGE_BYTES: usize = 0x400;
    const SAMPLE_PE_OFFSET: u32 = 0x80;
    const SAMPLE_PE_HEADER: usize = 0x80;
    const SAMPLE_COFF: usize = SAMPLE_PE_HEADER + U32_BYTES;
    const SAMPLE_OPTIONAL: usize = SAMPLE_COFF + COFF_OPTIONAL_AT;
    const SAMPLE_LINKER_MAJOR: u16 = 5;
    const SAMPLE_LINKER_MINOR: u16 = 1;
    const SAMPLE_IMAGE_BASE_64: u64 = 0x1_4000_0000;
    const SAMPLE_IMAGE_BASE_32: u32 = 0x0040_0000;

    /// The header facts a synthetic fixture image should carry.
    struct SyntheticPe
    {
        is_64_bit: bool,
        large_address_aware: bool,
    }

    #[test]
    fn reads_bitness_laa_and_subsystem()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-engine-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("fixture");
        let path = root.join("gta_sa.exe");
        fs::write(
            &path,
            synthetic_pe(SyntheticPe {
                is_64_bit: false,
                large_address_aware: true,
            }),
        )
        .fixture("exe");
        let report = inspect_engine(&root).fixture("inspect");
        assert_eq!(report.image.machine, "x86");
        assert!(!report.image.is_64_bit);
        assert!(report.image.large_address_aware);
        assert_eq!(report.image.subsystem, "windows-gui");
        assert_eq!(report.image.subsystem_version, "5.1"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(
            report
                .notes
                .iter()
                .any(|note| note.contains("32-bit image"))
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn synthetic_pe(shape: SyntheticPe) -> Vec<u8>
    {
        let is_64_bit = shape.is_64_bit;
        let laa = shape.large_address_aware;
        // A fixed-size image: every field range below is a constant, which
        // clippy checks against the array's length.
        let mut bytes = [0u8; SAMPLE_IMAGE_BYTES];
        bytes[..U16_BYTES].copy_from_slice(b"MZ");
        bytes[PE_HEADER_OFFSET_AT..PE_HEADER_OFFSET_AT + U32_BYTES]
            .copy_from_slice(&SAMPLE_PE_OFFSET.to_le_bytes());
        bytes[SAMPLE_PE_HEADER..SAMPLE_PE_HEADER + U32_BYTES].copy_from_slice(b"PE\0\0");
        bytes[SAMPLE_COFF..SAMPLE_COFF + U16_BYTES]
            .copy_from_slice(&(if is_64_bit { MACHINE_X86_64 } else { MACHINE_X86 }).to_le_bytes());
        bytes[SAMPLE_COFF + COFF_CHARACTERISTICS_AT..SAMPLE_OPTIONAL]
            .copy_from_slice(&(if laa { CHARACTERISTICS_LARGE_ADDRESS_AWARE } else { 0u16 }).to_le_bytes());
        if is_64_bit
        {
            bytes[SAMPLE_OPTIONAL..SAMPLE_OPTIONAL + U16_BYTES].copy_from_slice(&PE32_PLUS_MAGIC.to_le_bytes());
            bytes[SAMPLE_OPTIONAL + PE32_PLUS_IMAGE_BASE_AT..SAMPLE_OPTIONAL + PE32_PLUS_IMAGE_BASE_AT + U64_BYTES]
                .copy_from_slice(&SAMPLE_IMAGE_BASE_64.to_le_bytes());
        }
        else
        {
            bytes[SAMPLE_OPTIONAL..SAMPLE_OPTIONAL + U16_BYTES].copy_from_slice(&PE32_MAGIC.to_le_bytes());
            bytes[SAMPLE_OPTIONAL + PE32_IMAGE_BASE_AT..SAMPLE_OPTIONAL + PE32_IMAGE_BASE_AT + U32_BYTES]
                .copy_from_slice(&SAMPLE_IMAGE_BASE_32.to_le_bytes());
        }
        bytes[SAMPLE_OPTIONAL + OPTIONAL_MAJOR_LINKER_AT..SAMPLE_OPTIONAL + OPTIONAL_MINOR_LINKER_AT]
            .copy_from_slice(&SAMPLE_LINKER_MAJOR.to_le_bytes());
        bytes[SAMPLE_OPTIONAL + OPTIONAL_MINOR_LINKER_AT..SAMPLE_OPTIONAL + OPTIONAL_MINOR_LINKER_AT + U16_BYTES]
            .copy_from_slice(&SAMPLE_LINKER_MINOR.to_le_bytes());
        bytes[SAMPLE_OPTIONAL + OPTIONAL_SUBSYSTEM_AT..SAMPLE_OPTIONAL + OPTIONAL_SUBSYSTEM_AT + U16_BYTES]
            .copy_from_slice(&SUBSYSTEM_WINDOWS_GUI.to_le_bytes());
        return bytes.to_vec();
    }
}
