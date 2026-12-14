//! The tuned GTA San Andreas d3d9.ini, its UTF-16 encoding, and whether an install replaces it.

/// A tuned local-install configuration for GTA San Andreas. The stock SKIF
/// profile has `d3d9=false` (the game's API) while hooking D3D11/DDraw, and its
/// D3D11 hook engine reported corrupted hooks before the crash. This config
/// hooks only D3D9, leaves the unrelated APIs alone, and keeps SK's Steam
/// enhancements off the non-Steam executable.
pub(super) const SPECIAL_K_SA_INI: &str = "\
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
pub(super) const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];

/// One UTF-16 code unit is two bytes.
#[cfg(test)]
pub(super) const UTF16_CODE_UNIT_BYTES: usize = 2;

/// Whether an install replaces an existing local config.
#[derive(Clone, Copy)]
pub(super) enum ConfigPolicy
{
    KeepExisting,
    Replace,
}

impl ConfigPolicy
{
    pub(super) fn is_replacing(self) -> bool
    {
        return matches!(self, ConfigPolicy::Replace);
    }
}

pub(super) fn utf16le_with_bom(text: &str) -> Vec<u8>
{
    let mut bytes = UTF16_LE_BOM.to_vec();
    for unit in text.encode_utf16()
    {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    return bytes;
}
