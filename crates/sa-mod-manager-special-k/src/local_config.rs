//! The local GTA San Andreas Special K wrapper's file names, tuned d3d9.ini
//! and UTF-16 encoding.

/// The proxy name Special K's local install uses for a DirectX 9 game.
pub const LOCAL_PROXY: &str = "d3d9.dll";
/// The per-DLL configuration Special K reads for a local install. It is named
/// after the proxy DLL, not `SpecialK.ini` (which belongs to the global mode).
pub const LOCAL_CONFIG: &str = "d3d9.ini";
/// The manifest owner marker for both files.
pub const LOCAL_OWNER: &str = "special-k-local";
/// The 32-bit Special K payload; GTA San Andreas is a 32-bit game.
pub const SPECIAL_K_32: &str = "SpecialK32.dll";

/// A tuned local-install configuration for GTA San Andreas. The stock SKIF
/// profile has `d3d9=false` (the game's API) while hooking D3D11/DDraw, and its
/// D3D11 hook engine reported corrupted hooks before the crash. This config
/// hooks only D3D9, leaves the unrelated APIs alone, and keeps SK's Steam
/// enhancements off the non-Steam executable.
pub const SPECIAL_K_SA_INI: &str = "\
[Compatibility.General]\r
AsyncInit=false\r
RehookLoadLibrary=false\r
\r
[SpecialK.System]\r
Silent=false\r
UseCrashHandler=true\r
EnableCrashSuppression=false\r
\r
[API.Hook]\r
ddraw=false\r
d3d8=false\r
d3d9=true\r
d3d9ex=false\r
d3d11=false\r
d3d12=false\r
\r
[Textures.D3D11]\r
Cache=false\r
\r
[D3D11.Hooks]\r
EnableGlobalCache=false\r
EnableLocalCache=false\r
\r
[DXGI.Hooks]\r
EnableGlobalCache=false\r
EnableLocalCache=false\r
\r
[Steam.System]\r
AutoInjectSteamAPI=false\r
ForceLoadSteamAPI=false\r
PreLoadSteamClient=false\r
PreLoadSteamOverlay=false\r
\r
[Steam.Log]\r
Silent=true\r
";

/// The byte-order mark every local Special K config starts with.
pub const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];

/// Whether an install replaces an existing local config.
#[derive(Clone, Copy)]
pub enum ConfigPolicy
{
    KeepExisting,
    Replace,
}

impl ConfigPolicy
{
    pub fn is_replacing(self) -> bool
    {
        return matches!(self, ConfigPolicy::Replace);
    }
}

pub fn utf16le_with_bom(text: &str) -> Vec<u8>
{
    let mut bytes = UTF16_LE_BOM.to_vec();
    for unit in text.encode_utf16()
    {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    return bytes;
}
