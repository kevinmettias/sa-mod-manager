//! A made-up game folder, and the codecs asked about it.

use sa_mod_manager_plugin_host::Codec;
use std::path::{Path, PathBuf};

pub(super) struct Install
{
    root: PathBuf,
}

impl Install
{
    pub(super) fn new(name: &str) -> Self
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-shipped-modules-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture folder");
        return Self { root };
    }

    pub(super) fn root(&self) -> &Path
    {
        return &self.root;
    }

    /// Write a file by its path in the game folder.
    pub(super) fn write(&self, name: &str, bytes: &[u8])
    {
        let path = self.root.join(name);
        std::fs::create_dir_all(path.parent().expect("a file has a folder")).expect("create its folder");
        std::fs::write(path, bytes).expect("write fixture file");
    }
}

impl Drop for Install
{
    fn drop(&mut self)
    {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A codec as the package that owns it ships it.
pub(super) struct ShippedCodec
{
    id: String,
    module: PathBuf,
}

/// Find a codec by its id: `<package>.<codec>`.
pub(super) fn shipped_codec(codec_id: &str) -> ShippedCodec
{
    let (package, _) = codec_id.split_once('.').expect("a codec id starts with its package");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("packages").join(package);
    let module = ["codecs.wasm", "domain.wasm"]
        .into_iter()
        .map(|module| return folder.join(module))
        .find(|module| return module.is_file())
        .expect("the package ships a module");
    return ShippedCodec { id: codec_id.to_string(), module };
}

impl ShippedCodec
{
    /// The codec, asked about this game folder.
    pub(super) fn of<'a>(&'a self, install: &'a Install) -> Codec<'a>
    {
        return Codec { id: &self.id, module: &self.module, contract: "1.0", install_root: install.root(), kept_in: None };
    }
}

/// Bytes that look random but are the same on every run.
pub(super) fn noise(len: usize) -> Vec<u8>
{
    let mut state = 0x9e37_79b9u32;
    let mut bytes = Vec::with_capacity(len.next_multiple_of(4));
    while bytes.len() < len
    {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        bytes.extend_from_slice(&state.to_le_bytes());
    }
    bytes.truncate(len);
    return bytes;
}

/// Write `value` into fixture bytes at `offset`.
pub(super) fn put(bytes: &mut [u8], offset: usize, value: &[u8])
{
    bytes
        .get_mut(offset..)
        .and_then(|rest| return rest.get_mut(..value.len()))
        .expect("the value lies inside the fixture")
        .copy_from_slice(value);
}

/// Archive bytes in the real VPP_PC version 4 framing.
pub(super) fn pack_vpp(entries: &[(&str, &[u8])]) -> Vec<u8>
{
    let align_up = |value: usize, alignment: usize| -> usize
    {
        let mask = alignment.saturating_sub(1);
        return value
            .saturating_add(mask)
            .checked_div(alignment)
            .unwrap_or(0)
            .saturating_mul(alignment);
    };
    let mut names = Vec::new();
    let mut extensions = Vec::new();
    let mut records = Vec::new();
    for (full_name, data) in entries
    {
        let (name, extension) = match full_name.rsplit_once('.')
        {
            Some((name, extension)) => (name, extension),
            None => (*full_name, ""),
        };
        let name_offset = u32::try_from(names.len()).unwrap_or(0);
        names.extend_from_slice(name.as_bytes());
        names.push(0);
        let extension_offset = u32::try_from(extensions.len()).unwrap_or(0);
        extensions.extend_from_slice(extension.as_bytes());
        extensions.push(0);
        records.push((name_offset, extension_offset, *data));
    }
    let offsets_len = records.len().saturating_mul(28);
    let names_offset = align_up(0x800usize.saturating_add(offsets_len), 0x800);
    let extensions_offset = align_up(names_offset.saturating_add(names.len()), 0x800);
    let data_offset = align_up(extensions_offset.saturating_add(extensions.len()), 0x800);
    let mut bodies = Vec::new();
    let mut body_offsets = Vec::new();
    for (_, _, data) in &records
    {
        let aligned = align_up(bodies.len(), 16);
        bodies.resize(aligned, 0);
        body_offsets.push(u32::try_from(bodies.len()).unwrap_or(0));
        bodies.extend_from_slice(data);
    }
    let file_len = data_offset.saturating_add(bodies.len());
    let mut out = vec![0u8; file_len];
    put(&mut out, 0, &0x5189_0ACEu32.to_le_bytes());
    put(&mut out, 4, &4u32.to_le_bytes());
    put(&mut out, 0x154, &u32::try_from(records.len()).unwrap_or(0).to_le_bytes());
    put(&mut out, 0x15c, &u32::try_from(offsets_len).unwrap_or(0).to_le_bytes());
    put(&mut out, 0x160, &u32::try_from(names.len()).unwrap_or(0).to_le_bytes());
    put(&mut out, 0x164, &u32::try_from(extensions.len()).unwrap_or(0).to_le_bytes());
    put(&mut out, 0x16c, &u32::MAX.to_le_bytes());
    for (index, (name_offset, extension_offset, data)) in records.iter().enumerate()
    {
        let row = 0x800usize.saturating_add(index.saturating_mul(28));
        let body_offset = body_offsets.get(index).copied().unwrap_or(0);
        put(&mut out, row, &name_offset.to_le_bytes());
        put(&mut out, row.saturating_add(4), &extension_offset.to_le_bytes());
        put(&mut out, row.saturating_add(12), &body_offset.to_le_bytes());
        put(
            &mut out,
            row.saturating_add(16),
            &u32::try_from(data.len()).unwrap_or(0).to_le_bytes(),
        );
        put(&mut out, row.saturating_add(20), &u32::MAX.to_le_bytes());
    }
    put(&mut out, names_offset, &names);
    put(&mut out, extensions_offset, &extensions);
    put(&mut out, data_offset, &bodies);
    return out;
}
