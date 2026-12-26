#![cfg_attr(not(test), allow(dead_code))]
//! Code families package data cannot express (MM-D19, OD1): the host builds
//! this registry value at startup and passes it to the generic engines. There
//! is no global or static lookup.

mod sandbox;
#[cfg(test)]
mod gta_v;
#[cfg(test)]
mod saints_row_2;
#[cfg(test)]
mod saints_row_3;

use crate::capabilities::world_map::{MapImage, MarkerPosition};
use crate::prelude::{AppError, CodecId, Path, PathBuf};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Reads item names from a game file.
pub(crate) trait ItemNamesCodec
{
    fn item_names(
        &self,
        codec_id: &str,
        install_root: &Path,
        file: &str,
        prefix: &str,
    ) -> Result<Option<Vec<(String, String)>>, AppError>;
}

/// Identity of the source files a codec reads.
pub(crate) trait SourceIdentityCodec
{
    fn source_identity(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<String>, AppError>;
}

/// Decodes a map image from the install's own files.
pub(crate) trait MapDecoder
{
    fn map_image(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>;
}

/// Decodes a save body that wraps an encrypted or packed format.
pub(crate) trait SaveDecoder
{
    fn decrypt_save(
        &self,
        codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>;
}

/// Encodes what a [`SaveDecoder`] returned as a save file again.
pub(crate) trait SaveEncoder
{
    fn encrypt_save(
        &self,
        codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>;
}

/// Reads the world positions of one checklist category.
pub(crate) trait MarkerProvider
{
    fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<MarkerPosition>>, AppError>;
}

/// Package-declared official codec executed as a sandboxed WebAssembly module.
struct BuiltinPluginCodec
{
    module_path: PathBuf,
    contract: String,
}

impl BuiltinPluginCodec
{
    fn from_module(module_path: PathBuf, contract: &str) -> Self
    {
        return Self {
            module_path,
            contract: contract.to_string(),
        };
    }

    fn codec(&self, codec_id: &str) -> Result<ExternalCodec, AppError>
    {
        return Ok(ExternalCodec {
            codec_id: CodecId::parse(codec_id).map_err(AppError::Usage)?,
            module_path: self.module_path.clone(),
            contract: self.contract.clone(),
        });
    }
}

impl ItemNamesCodec for BuiltinPluginCodec
{
    fn item_names(
        &self,
        codec_id: &str,
        install_root: &Path,
        file: &str,
        prefix: &str,
    ) -> Result<Option<Vec<(String, String)>>, AppError>
    {
        let codec = self.codec(codec_id)?;
        return sandbox::item_names(&codec, install_root, file, prefix);
    }
}

impl SourceIdentityCodec for BuiltinPluginCodec
{
    fn source_identity(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        let codec = self.codec(codec_id)?;
        return sandbox::source_identity(&codec, install_root, grid, name);
    }
}

impl MapDecoder for BuiltinPluginCodec
{
    fn map_image(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        let codec = self.codec(codec_id)?;
        return sandbox::map_image(&codec, install_root, grid, name);
    }
}

impl SaveDecoder for BuiltinPluginCodec
{
    fn decrypt_save(
        &self,
        codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>
    {
        let codec = self.codec(codec_id)?;
        return sandbox::decrypt_save(&codec, install_root, bytes);
    }
}

impl SaveEncoder for BuiltinPluginCodec
{
    fn encrypt_save(
        &self,
        codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>
    {
        let codec = self.codec(codec_id)?;
        return sandbox::encrypt_save(&codec, install_root, bytes);
    }
}

impl MarkerProvider for BuiltinPluginCodec
{
    fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<MarkerPosition>>, AppError>
    {
        let codec = self.codec(codec_id)?;
        return sandbox::marker_positions(&codec, install_root);
    }
}

/// A codec id family pattern: a namespace plus a name suffix
/// (`gta-sa.<name>-positions`).
struct CodecPattern
{
    namespace: String,
    suffix: String,
}

impl CodecPattern
{
    fn matches(&self, id: &CodecId) -> bool
    {
        return id.namespace() == self.namespace
            && id.name().ends_with(self.suffix.as_str())
            && id.name().len() > self.suffix.len();
    }
}

fn patterns_overlap(left: &CodecPattern, right: &CodecPattern) -> bool
{
    return left.namespace == right.namespace
        && (left.suffix.ends_with(right.suffix.as_str())
            || right.suffix.ends_with(left.suffix.as_str()));
}

fn validate_exact_id<'a>(
    existing: impl Iterator<Item = &'a CodecId>,
    patterns: impl Iterator<Item = &'a CodecPattern>,
    id: &str,
) -> Result<CodecId, String>
{
    let codec_id = CodecId::parse(id)?;
    for known in existing
    {
        if known == &codec_id
        {
            return Err(format!("codec `{codec_id}` is registered twice"));
        }
    }
    for pattern in patterns
    {
        if pattern.matches(&codec_id)
        {
            return Err(format!(
                "codec `{codec_id}` is already covered by the `{}.*{}` family",
                pattern.namespace, pattern.suffix
            ));
        }
    }
    return Ok(codec_id);
}

/// Typed codec collections keyed by `CodecId`; each capability has its own
/// registry so support is explicit rather than a broad trait's `None`.
struct CodecRegistry
{
    item_names: BTreeMap<CodecId, Box<dyn ItemNamesCodec>>,
    source_identities: BTreeMap<CodecId, Box<dyn SourceIdentityCodec>>,
    source_identity_patterns: Vec<(CodecPattern, Box<dyn SourceIdentityCodec>)>,
    map_decoders: BTreeMap<CodecId, Box<dyn MapDecoder>>,
    save_decoders: BTreeMap<CodecId, Box<dyn SaveDecoder>>,
    save_encoders: BTreeMap<CodecId, Box<dyn SaveEncoder>>,
    marker_providers: BTreeMap<CodecId, Box<dyn MarkerProvider>>,
    marker_patterns: Vec<(CodecPattern, Box<dyn MarkerProvider>)>,
}

impl CodecRegistry
{
    fn new() -> Self
    {
        return Self {
            item_names: BTreeMap::new(),
            source_identities: BTreeMap::new(),
            source_identity_patterns: Vec::new(),
            map_decoders: BTreeMap::new(),
            save_decoders: BTreeMap::new(),
            save_encoders: BTreeMap::new(),
            marker_providers: BTreeMap::new(),
            marker_patterns: Vec::new(),
        };
    }

    fn register_item_names(
        &mut self,
        id: &str,
        codec: Box<dyn ItemNamesCodec>,
    ) -> Result<(), String>
    {
        let codec_id = validate_exact_id(
            self.item_names.keys(),
            std::iter::empty(),
            id,
        )?;
        self.item_names.insert(codec_id, codec);
        return Ok(());
    }

    fn register_source_identity(
        &mut self,
        id: &str,
        codec: Box<dyn SourceIdentityCodec>,
    ) -> Result<(), String>
    {
        let codec_id = validate_exact_id(
            self.source_identities.keys(),
            self.source_identity_patterns.iter().map(|(pattern, _)| pattern),
            id,
        )?;
        self.source_identities.insert(codec_id, codec);
        return Ok(());
    }

    fn register_map_decoder(
        &mut self,
        id: &str,
        codec: Box<dyn MapDecoder>,
    ) -> Result<(), String>
    {
        let codec_id = validate_exact_id(
            self.map_decoders.keys(),
            std::iter::empty(),
            id,
        )?;
        self.map_decoders.insert(codec_id, codec);
        return Ok(());
    }

    fn register_save_decoder(
        &mut self,
        id: &str,
        codec: Box<dyn SaveDecoder>,
    ) -> Result<(), String>
    {
        let codec_id = validate_exact_id(
            self.save_decoders.keys(),
            std::iter::empty(),
            id,
        )?;
        self.save_decoders.insert(codec_id, codec);
        return Ok(());
    }

    fn register_save_encoder(
        &mut self,
        id: &str,
        codec: Box<dyn SaveEncoder>,
    ) -> Result<(), String>
    {
        let codec_id = validate_exact_id(
            self.save_encoders.keys(),
            std::iter::empty(),
            id,
        )?;
        self.save_encoders.insert(codec_id, codec);
        return Ok(());
    }

    fn register_marker_provider(
        &mut self,
        id: &str,
        codec: Box<dyn MarkerProvider>,
    ) -> Result<(), String>
    {
        let codec_id = validate_exact_id(
            self.marker_providers.keys(),
            self.marker_patterns.iter().map(|(pattern, _)| pattern),
            id,
        )?;
        self.marker_providers.insert(codec_id, codec);
        return Ok(());
    }

    fn register_source_identity_pattern(
        &mut self,
        namespace: &str,
        suffix: &str,
        codec: Box<dyn SourceIdentityCodec>,
    ) -> Result<(), String>
    {
        let pattern = CodecPattern {
            namespace: namespace.to_string(),
            suffix: suffix.to_string(),
        };
        if let Some((existing, _)) = self
            .source_identity_patterns
            .iter()
            .find(|(existing, _)| return patterns_overlap(existing, &pattern))
        {
            if existing.namespace == namespace && existing.suffix == suffix
            {
                return Err(format!(
                    "codec pattern `{namespace}.*{suffix}` is registered twice"
                ));
            }
            return Err(format!(
                "codec pattern `{namespace}.*{suffix}` overlaps registered pattern `{}.*{}`",
                existing.namespace, existing.suffix
            ));
        }
        if let Some(id) = self.source_identities.keys().find(|id| pattern.matches(id))
        {
            return Err(format!(
                "codec pattern `{namespace}.*{suffix}` overlaps registered codec `{id}`"
            ));
        }
        self.source_identity_patterns.push((pattern, codec));
        return Ok(());
    }

    fn register_marker_pattern(
        &mut self,
        namespace: &str,
        suffix: &str,
        codec: Box<dyn MarkerProvider>,
    ) -> Result<(), String>
    {
        let pattern = CodecPattern {
            namespace: namespace.to_string(),
            suffix: suffix.to_string(),
        };
        if let Some((existing, _)) = self
            .marker_patterns
            .iter()
            .find(|(existing, _)| return patterns_overlap(existing, &pattern))
        {
            if existing.namespace == namespace && existing.suffix == suffix
            {
                return Err(format!(
                    "codec pattern `{namespace}.*{suffix}` is registered twice"
                ));
            }
            return Err(format!(
                "codec pattern `{namespace}.*{suffix}` overlaps registered pattern `{}.*{}`",
                existing.namespace, existing.suffix
            ));
        }
        if let Some(id) = self.marker_providers.keys().find(|id| pattern.matches(id))
        {
            return Err(format!(
                "codec pattern `{namespace}.*{suffix}` overlaps registered codec `{id}`"
            ));
        }
        self.marker_patterns.push((pattern, codec));
        return Ok(());
    }
}

/// Register one package-declared codec module under its exact id or family.
fn register_declared_builtin(
    registry: &mut CodecRegistry,
    spec: &crate::capabilities::package_store::BuiltinCodecSpec,
) -> Result<(), String>
{
    use crate::capabilities::package_store::{BuiltinCodecCapability, BuiltinCodecSpec};
    let (id, namespace, suffix, module_path, contract, capabilities) = match spec
    {
        BuiltinCodecSpec::Exact {
            id,
            module_path,
            contract,
            capabilities,
            ..
        } => (Some(id), None, None, module_path, contract, capabilities),
        BuiltinCodecSpec::Family {
            namespace,
            suffix,
            module_path,
            contract,
            capabilities,
            ..
        } => (
            None,
            Some(namespace),
            Some(suffix),
            module_path,
            contract,
            capabilities,
        ),
    };
    let codec = |_capability: BuiltinCodecCapability| -> BuiltinPluginCodec {
        return BuiltinPluginCodec::from_module(module_path.clone(), contract);
    };
    for capability in capabilities
    {
        match capability
        {
            BuiltinCodecCapability::ItemNames =>
            {
                let Some(id) = id else
                {
                    return Err("codec family cannot register item names".to_string());
                };
                registry.register_item_names(
                    id.as_str(),
                    Box::new(codec(*capability)),
                )?;
            }
            BuiltinCodecCapability::SourceIdentity =>
            {
                if let Some(id) = id
                {
                    registry.register_source_identity(
                        id.as_str(),
                        Box::new(codec(*capability)),
                    )?;
                }
                else if let (Some(namespace), Some(suffix)) = (namespace, suffix)
                {
                    registry.register_source_identity_pattern(
                        namespace,
                        suffix,
                        Box::new(codec(*capability)),
                    )?;
                }
            }
            BuiltinCodecCapability::MapImage =>
            {
                let Some(id) = id else
                {
                    return Err("codec family cannot register map images".to_string());
                };
                registry.register_map_decoder(
                    id.as_str(),
                    Box::new(codec(*capability)),
                )?;
            }
            BuiltinCodecCapability::DecryptSave =>
            {
                let Some(id) = id else
                {
                    return Err("codec family cannot register save decryption".to_string());
                };
                registry.register_save_decoder(
                    id.as_str(),
                    Box::new(codec(*capability)),
                )?;
            }
            BuiltinCodecCapability::EncryptSave =>
            {
                let Some(id) = id else
                {
                    return Err("codec family cannot register save encryption".to_string());
                };
                registry.register_save_encoder(
                    id.as_str(),
                    Box::new(codec(*capability)),
                )?;
            }
            BuiltinCodecCapability::MarkerPositions =>
            {
                if let Some(id) = id
                {
                    registry.register_marker_provider(
                        id.as_str(),
                        Box::new(codec(*capability)),
                    )?;
                }
                else if let (Some(namespace), Some(suffix)) = (namespace, suffix)
                {
                    registry.register_marker_pattern(
                        namespace,
                        suffix,
                        Box::new(codec(*capability)),
                    )?;
                }
            }
        }
    }
    return Ok(());
}

/// Built-in codec declarations from all loaded packages.
fn package_builtin_codecs()
-> Vec<crate::capabilities::package_store::BuiltinCodecSpec>
{
    return crate::capabilities::PackageCatalogs::from_platform()
        .builtin_codecs()
        .to_vec();
}

#[cfg(test)]
fn register_package_builtin_codecs(registry: &mut CodecRegistry) -> Result<(), String>
{
    for declaration in &package_builtin_codecs()
    {
        register_declared_builtin(registry, declaration)?;
    }
    return Ok(());
}

/// A codec a package ships as a sandboxed WebAssembly module.
#[derive(Clone)]
pub(crate) struct ExternalCodec
{
    pub(crate) codec_id: CodecId,
    pub(crate) module_path: PathBuf,
    pub(crate) contract: String,
}

/// What a codec id resolves to: a compiled implementation or an external module.
enum CodecLookup<'a, T: ?Sized>
{
    Compiled(&'a T),
    External(ExternalCodec),
}

/// The codec set value passed to the capability engines.
pub(crate) struct CodecSet
{
    registry: CodecRegistry,
    external: RefCell<BTreeMap<CodecId, ExternalCodec>>,
}

impl CodecSet
{
    /// Build a codec set from the host's loaded package catalogues.
    pub(crate) fn from_catalogs(catalogs: &crate::capabilities::PackageCatalogs) -> Self
    {
        let mut registry = CodecRegistry::new();
        for declaration in catalogs.builtin_codecs()
        {
            if let Err(err) = register_declared_builtin(&mut registry, declaration)
            {
                crate::logging::log_warn!(
                    "skipping package-declared codec implementation: {err}"
                );
            }
        }
        return Self {
            registry,
            external: RefCell::new(BTreeMap::new()),
        };
    }

    pub(crate) fn new() -> Self
    {
        return Self::from_catalogs(&crate::capabilities::PackageCatalogs::from_platform());
    }

    /// Declare a codec a loaded package ships as a sandboxed module.
    pub(crate) fn encode_plugin_hex(bytes: &[u8]) -> String
    {
        return sandbox::encode_hex(bytes);
    }

    pub(crate) fn decode_plugin_hex(text: &str) -> Result<Vec<u8>, String>
    {
        return sandbox::decode_hex(text);
    }

    pub(crate) fn invoke_plugin(
        plugin: &crate::capabilities::package_store::ExternalPluginSpec,
        install_root: &Path,
        operation: &str,
        payload: &serde_json::Value,
    ) -> Result<serde_json::Value, AppError>
    {
        return sandbox::invoke_plugin(plugin, install_root, operation, payload);
    }

    pub(crate) fn declare_external(
        &self,
        spec: &crate::capabilities::package_store::ExternalCodecSpec,
    )
    {
        let codec = ExternalCodec {
            codec_id: spec.id.clone(),
            module_path: spec.module_path.clone(),
            contract: spec.contract.clone(),
        };
        self.external.borrow_mut().insert(spec.id.clone(), codec);
    }

    fn find<'a, T: ?Sized>(
        &'a self,
        exact: &'a BTreeMap<CodecId, Box<T>>,
        patterns: &'a [(CodecPattern, Box<T>)],
        codec_id: &str,
    ) -> Result<Option<CodecLookup<'a, T>>, AppError>
    {
        let Ok(parsed) = CodecId::parse(codec_id) else
        {
            return Ok(None);
        };
        // A package-declared external implementation overrides a compiled
        // implementation with the same id, matching the generic plugin rule
        // that official and third-party codecs use one resolution path.
        if let Some(module) = self.external.borrow().get(&parsed)
        {
            return Ok(Some(CodecLookup::External(module.clone())));
        }
        if let Some(codec) = exact.get(&parsed)
        {
            return Ok(Some(CodecLookup::Compiled(codec.as_ref())));
        }
        for (pattern, codec) in patterns
        {
            if pattern.matches(&parsed)
            {
                return Ok(Some(CodecLookup::Compiled(codec.as_ref())));
            }
        }
        return Ok(None);
    }

    /// Item names read by a codec from one effective game file.
    pub(crate) fn item_names(
        &self,
        codec_id: &str,
        install_root: &Path,
        file: &str,
        prefix: &str,
    ) -> Result<Option<Vec<(String, String)>>, AppError>
    {
        let Some(codec) = self.find(
            &self.registry.item_names,
            &[],
            codec_id,
        )? else
        {
            return Ok(None);
        };
        return match codec
        {
            CodecLookup::Compiled(codec) => codec.item_names(codec_id, install_root, file, prefix),
            CodecLookup::External(module) => sandbox::item_names(&module, install_root, file, prefix),
        };
    }

    /// Content identity of a codec's source files, when available.
    pub(crate) fn source_identity(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        let Some(codec) = self.find(
            &self.registry.source_identities,
            &self.registry.source_identity_patterns,
            codec_id,
        )? else
        {
            return Ok(None);
        };
        return match codec
        {
            CodecLookup::Compiled(codec) => codec.source_identity(codec_id, install_root, grid, name),
            CodecLookup::External(module) => sandbox::source_identity(&module, install_root, grid, name),
        };
    }

    /// Decode the map image a codec reads from the install's own files.
    pub(crate) fn map_image(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        let Some(codec) = self.find(
            &self.registry.map_decoders,
            &[],
            codec_id,
        )? else
        {
            return Ok(None);
        };
        return match codec
        {
            CodecLookup::Compiled(codec) => codec.map_image(codec_id, install_root, grid, name),
            CodecLookup::External(module) => sandbox::map_image(&module, install_root, grid, name),
        };
    }

    /// Decode a save body for codecs that wrap an encrypted save format.
    pub(crate) fn decrypt_save(
        &self,
        codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>
    {
        let Some(codec) = self.find(
            &self.registry.save_decoders,
            &[],
            codec_id,
        )? else
        {
            return Ok(None);
        };
        return match codec
        {
            CodecLookup::Compiled(codec) => codec.decrypt_save(codec_id, install_root, bytes),
            CodecLookup::External(module) => sandbox::decrypt_save(&module, install_root, bytes),
        };
    }

    /// The save file for what [`Self::decrypt_save`] returned, with values
    /// changed in place.
    pub(crate) fn encrypt_save(
        &self,
        codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>
    {
        let Some(codec) = self.find(
            &self.registry.save_encoders,
            &[],
            codec_id,
        )? else
        {
            return Ok(None);
        };
        return match codec
        {
            CodecLookup::Compiled(codec) => codec.encrypt_save(codec_id, install_root, bytes),
            CodecLookup::External(module) => sandbox::encrypt_save(&module, install_root, bytes),
        };
    }

    /// Read the world positions of one checklist category.
    pub(crate) fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<MarkerPosition>>, AppError>
    {
        let Some(codec) = self.find(
            &self.registry.marker_providers,
            &self.registry.marker_patterns,
            codec_id,
        )? else
        {
            return Ok(None);
        };
        return match codec
        {
            CodecLookup::Compiled(codec) => codec.marker_positions(codec_id, install_root),
            CodecLookup::External(module) => sandbox::marker_positions(&module, install_root),
        };
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn wat_text(text: &str) -> String
    {
        return text.replace('\\', "\\\\").replace('"', "\\\"");
    }

    fn sandbox_fixture(name: &str, wat: &str) -> PathBuf
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-codec-sandbox-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create sandbox fixture root");
        let path = root.join("codec.wasm");
        std::fs::write(&path, wat).expect("write codec fixture");
        return path;
    }

    fn unnamed(worlds: &[[f64; 2]]) -> Vec<MarkerPosition>
    {
        return worlds.iter().map(|world| MarkerPosition { id: None, world: *world }).collect();
    }

    fn external_codec(id: &str, module_path: PathBuf) -> crate::capabilities::package_store::ExternalCodecSpec
    {
        return crate::capabilities::package_store::ExternalCodecSpec {
            id: CodecId::parse(id).expect("valid codec id"),
            module: "codec.wasm".to_string(),
            contract: "1.0".to_string(),
            module_path,
        };
    }

    fn decode_wat(response: &str) -> String
    {
        let escaped = wat_text(response);
        let length = response.len();
        return format!(
            r#"(module
                (memory (export "memory") 1)
                (global $next (mut i32) (i32.const 4096))
                (func (export "alloc") (param $len i32) (result i32)
                    (local $ptr i32)
                    (local.set $ptr (global.get $next))
                    (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                    (local.get $ptr))
                (data (i32.const 0) "{escaped}")
                (func (export "run") (param i32 i32) (result i64)
                    (i64.const {length})))"#
        );
    }

    #[test]
    fn a_package_declared_external_codec_runs_in_the_sandbox()
    {
        let module_path = sandbox_fixture("decrypt", &decode_wat(r#"{"bytes_hex":"6869"}"#));
        let root = module_path.parent().expect("fixture root").to_path_buf();
        let codecs = CodecSet::new();
        codecs.declare_external(&external_codec("seventh.save", module_path));
        let decoded = codecs
            .decrypt_save("seventh.save", Path::new("."), &[1, 2])
            .expect("sandboxed codec executes")
            .expect("codec returns bytes");
        assert_eq!(decoded, b"hi");
        let encoded = codecs
            .encrypt_save("seventh.save", Path::new("."), &[1, 2])
            .expect("sandboxed codec executes")
            .expect("codec returns a save file");
        assert_eq!(encoded, b"hi");
        assert!(codecs
            .decrypt_save("unknown.save", Path::new("."), &[])
            .expect("an undeclared codec is still unknown")
            .is_none());
        assert!(codecs
            .encrypt_save("unknown.save", Path::new("."), &[])
            .expect("an undeclared codec is still unknown")
            .is_none());
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn an_external_codec_with_an_incompatible_contract_is_refused_at_runtime()
    {
        let codec = ExternalCodec {
            codec_id: CodecId::parse("seventh.save").expect("valid codec id"),
            module_path: PathBuf::from("missing.wasm"),
            contract: "2.0".to_string(),
        };
        let error = sandbox::decrypt_save(&codec, Path::new("."), b"save")
            .expect_err("an incompatible contract is refused before execution");
        assert!(
            error.to_string().contains("not supported") && error.to_string().contains("2.0"),
            "{error}"
        );
    }

    #[test]
    fn a_plugin_with_an_incompatible_contract_is_refused_at_runtime()
    {
        let plugin = crate::capabilities::package_store::ExternalPluginSpec {
            id: CodecId::parse("seventh.validator").expect("valid plugin id"),
            module: "plugins/validator.wasm".to_string(),
            contract: "2.0".to_string(),
            operations: vec!["validate_proposal".to_string()],
            module_path: PathBuf::from("missing.wasm"),
        };
        let error = CodecSet::invoke_plugin(
            &plugin,
            Path::new("."),
            crate::capabilities::PluginOperation::ValidateProposal.id(),
            &serde_json::json!({}),
        )
        .expect_err("an incompatible plugin contract is refused before execution");
        assert!(error.to_string().contains("not supported") && error.to_string().contains("2.0"), "{error}");
    }

    #[test]
    fn a_package_declared_plugin_operation_runs_in_the_sandbox()
    {
        let module_path = sandbox_fixture(
            "plugin",
            &decode_wat(r#"{"accepted":true,"reason":"ok"}"#),
        );
        let root = module_path.parent().expect("fixture root").to_path_buf();
        let plugin = crate::capabilities::package_store::ExternalPluginSpec {
            id: CodecId::parse("seventh.validator").expect("valid plugin id"),
            module: "plugins/validator.wasm".to_string(),
            contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
            operations: vec!["validate_proposal".to_string()],
            module_path,
        };
        let response = CodecSet::invoke_plugin(
            &plugin,
            &root,
            crate::capabilities::PluginOperation::ValidateProposal.id(),
            &serde_json::json!({ "proposal": { "plan_digest": "abc" } }),
        )
        .expect("plugin executes in the sandbox");
        assert_eq!(
            response.get("accepted").and_then(serde_json::Value::as_bool),
            Some(true)
        );
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn a_plugin_reads_only_contained_install_files()
    {
        let response = r#"{"accepted":true}"#;
        let escaped_response = wat_text(response);
        let response_length = response.len();
        let module_wat = |relative: &str| {
            let escaped_path = wat_text(relative);
            return format!(
                r#"(module
                    (import "host" "read_file" (func $read_file (param i32 i32 i32 i32) (result i32)))
                    (memory (export "memory") 1)
                    (global $next (mut i32) (i32.const 4096))
                    (func (export "alloc") (param $len i32) (result i32)
                        (local $ptr i32)
                        (local.set $ptr (global.get $next))
                        (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                        (local.get $ptr))
                    (data (i32.const 0) "{escaped_response}")
                    (data (i32.const 256) "{escaped_path}")
                    (func (export "run") (param i32 i32) (result i64)
                        (if (i32.lt_s
                                (call $read_file (i32.const 256) (i32.const {}) (i32.const 512) (i32.const 16))
                                (i32.const 0))
                            (then (unreachable)))
                        (i64.const {response_length})))"#,
                relative.len()
            );
        };
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-plugin-read-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create install fixture");
        std::fs::write(root.join("data.txt"), b"sample").expect("write install fixture");
        let plugin_for = |name: &str, relative: &str| {
            let module_path = root.join(name);
            std::fs::write(&module_path, module_wat(relative)).expect("write plugin module");
            return crate::capabilities::package_store::ExternalPluginSpec {
                id: CodecId::parse("seventh.reader").expect("valid plugin id"),
                module: name.to_string(),
                contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
                operations: vec!["validate_proposal".to_string()],
                module_path,
            };
        };
        let allowed = plugin_for("allowed.wasm", "data.txt");
        let response = CodecSet::invoke_plugin(
            &allowed,
            &root,
            crate::capabilities::PluginOperation::ValidateProposal.id(),
            &serde_json::json!({ "proposal": {} }),
        )
        .expect("a contained read succeeds");
        assert_eq!(
            response.get("accepted").and_then(serde_json::Value::as_bool),
            Some(true)
        );
        let denied = plugin_for("denied.wasm", "../outside.txt");
        let error = CodecSet::invoke_plugin(
            &denied,
            &root,
            crate::capabilities::PluginOperation::ValidateProposal.id(),
            &serde_json::json!({ "proposal": {} }),
        )
        .expect_err("a path outside the install root is refused");
        assert!(error.to_string().contains("execution failed"), "{error}");
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn an_external_codec_without_the_contract_exports_fails_explicitly()
    {
        let module_path = sandbox_fixture("empty", "\0asm\x01\0\0\0");
        let root = module_path.parent().expect("fixture root").to_path_buf();
        let codecs = CodecSet::new();
        codecs.declare_external(&external_codec("seventh.save", module_path));
        let error = codecs
            .decrypt_save("seventh.save", Path::new("."), &[])
            .expect_err("an empty module cannot satisfy the codec contract");
        assert!(error.to_string().contains("sandbox"), "{error}");
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn an_external_codec_reads_only_contained_install_files()
    {
        let escaped_response = wat_text(r#"{"identity":"file-ok"}"#);
        let response_length = r#"{"identity":"file-ok"}"#.len();
        let module_wat = |relative: &str| {
            let escaped_path = wat_text(relative);
            return format!(
                r#"(module
                    (import "host" "read_file" (func $read_file (param i32 i32 i32 i32) (result i32)))
                    (memory (export "memory") 1)
                    (global $next (mut i32) (i32.const 4096))
                    (func (export "alloc") (param $len i32) (result i32)
                        (local $ptr i32)
                        (local.set $ptr (global.get $next))
                        (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                        (local.get $ptr))
                    (data (i32.const 0) "{escaped_response}")
                    (data (i32.const 256) "{escaped_path}")
                    (func (export "run") (param i32 i32) (result i64)
                        (if (i32.lt_s
                                (call $read_file (i32.const 256) (i32.const {}) (i32.const 512) (i32.const 16))
                                (i32.const 0))
                            (then (unreachable)))
                        (i64.const {response_length})))"#,
                relative.len()
            );
        };
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-codec-read-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create install fixture");
        std::fs::write(root.join("data.txt"), b"sample").expect("write install fixture");
        let allowed_path = root.join("codec.wasm");
        std::fs::write(&allowed_path, module_wat("data.txt")).expect("write allowed module");
        let codecs = CodecSet::new();
        codecs.declare_external(&external_codec("seventh.source", allowed_path));
        assert_eq!(
            codecs
                .source_identity("seventh.source", &root, None, None)
                .expect("sandboxed source identity succeeds"),
            Some("file-ok".to_string())
        );
        let denied_path = root.join("denied.wasm");
        std::fs::write(&denied_path, module_wat("../outside.txt")).expect("write denied module");
        codecs.declare_external(&external_codec("seventh.denied", denied_path));
        let error = codecs
            .source_identity("seventh.denied", &root, None, None)
            .expect_err("a path outside the install root is refused");
        assert!(error.to_string().contains("execution failed"), "{error}");
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn an_external_codec_overrides_a_compiled_implementation()
    {
        let module_path = sandbox_fixture(
            "override",
            &decode_wat(r#"{"image":{"width":2,"height":1,"rgba_hex":"00000000ffffffff"}}"#),
        );
        let root = module_path.parent().expect("fixture root").to_path_buf();
        let codecs = CodecSet::new();
        codecs.declare_external(&external_codec("gta-sa.radar-tiles", module_path));
        let image = codecs
            .map_image("gta-sa.radar-tiles", Path::new("."), None, None)
            .expect("external override executes")
            .expect("external image present");
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.rgba, vec![0, 0, 0, 0, 255, 255, 255, 255]);
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn the_official_positions_codec_runs_as_a_sandboxed_wasm_module()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-wasm-codec-official-{}-{nanos}",
            std::process::id()
        ));
        let script = root.join("data").join("script");
        std::fs::create_dir_all(&script).expect("create install fixture");
        // CREATE_OYSTER_PICKUP 1.5 -2.5 0.0 -> global variable
        let mut call = vec![0x5a, 0x09];
        for value in [1.5f32, -2.5, 0.0]
        {
            call.push(6);
            call.extend_from_slice(&value.to_le_bytes());
        }
        call.extend_from_slice(&[2, 0x98, 0x2e]);
        std::fs::write(script.join("main.scm"), &call).expect("write fixture");
        let codecs = CodecSet::new();
        let identity = codecs
            .source_identity("gta-sa.oyster-positions", &root, None, None)
            .expect("embedded wasm codec executes")
            .expect("source identity present");
        assert_eq!(identity, crate::workspace::sha256_bytes(&call));
        assert_eq!(
            codecs
                .marker_positions("gta-sa.oyster-positions", &root)
                .expect("embedded wasm codec marker positions"),
            Some(unnamed(&[[1.5, -2.5]]))
        );
        for (codec, reason) in [
            ("gta-sa.snapshot-positions", "creates no snapshots"),
            ("gta-sa.seventh-positions", "names no collectible"),
        ]
        {
            let error = codecs.marker_positions(codec, &root).expect_err("nothing found is refused");
            assert!(error.to_string().contains(reason), "{codec}: {error}");
        }
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn an_external_codec_overrides_a_compiled_pattern_family()
    {
        let module_path = sandbox_fixture(
            "override-family",
            &decode_wat(r#"{"positions":[[1.5,2.5]]}"#),
        );
        let root = module_path.parent().expect("fixture root").to_path_buf();
        let codecs = CodecSet::new();
        codecs.declare_external(&external_codec("gta-sa.seventh-positions", module_path));
        let positions = codecs
            .marker_positions("gta-sa.seventh-positions", Path::new("."))
            .expect("external family override executes")
            .expect("external positions present");
        assert_eq!(positions, unnamed(&[[1.5, 2.5]]));
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn an_external_codec_response_is_validated()
    {
        let module_path = sandbox_fixture(
            "bad-map",
            &decode_wat(r#"{"image":{"width":2,"height":1,"rgba_hex":"00000000"}}"#),
        );
        let root = module_path.parent().expect("fixture root").to_path_buf();
        let codecs = CodecSet::new();
        codecs.declare_external(&external_codec("seventh.bad", module_path));
        let error = codecs
            .map_image("seventh.bad", Path::new("."), None, None)
            .expect_err("mismatched image payload is rejected");
        assert!(error.to_string().contains("rgba"), "{error}");
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn external_codec_protocols_cover_structured_codec_operations()
    {
        let map_path = sandbox_fixture(
            "map",
            &decode_wat(r#"{"image":{"width":1,"height":1,"rgba_hex":"ff0000ff"}}"#),
        );
        let map_root = map_path.parent().expect("fixture root").to_path_buf();
        let item_path = sandbox_fixture("items", &decode_wat(r#"{"items":[["a","Alpha"]]}"#));
        let item_root = item_path.parent().expect("fixture root").to_path_buf();
        let marker_path = sandbox_fixture("markers", &decode_wat(r#"{"positions":[[1.5,2.5]]}"#));
        let marker_root = marker_path.parent().expect("fixture root").to_path_buf();
        let codecs = CodecSet::new();
        codecs.declare_external(&external_codec("seventh.map", map_path));
        codecs.declare_external(&external_codec("seventh.items", item_path));
        codecs.declare_external(&external_codec("seventh.markers", marker_path));
        let image = codecs
            .map_image("seventh.map", Path::new("."), Some([2, 3]), Some("radar"))
            .expect("map image response")
            .expect("image present");
        assert_eq!((image.width, image.height), (1, 1));
        assert_eq!(image.rgba, vec![255, 0, 0, 255]);
        assert_eq!(
            codecs
                .item_names("seventh.items", Path::new("."), "items.dat", "ns")
                .expect("item names response"),
            Some(vec![("a".to_string(), "Alpha".to_string())])
        );
        assert_eq!(
            codecs
                .marker_positions("seventh.markers", Path::new("."))
                .expect("marker response"),
            Some(unnamed(&[[1.5, 2.5]]))
        );
        std::fs::remove_dir_all(&map_root).expect("remove map fixture");
        std::fs::remove_dir_all(&item_root).expect("remove item fixture");
        std::fs::remove_dir_all(&marker_root).expect("remove marker fixture");
    }

    #[test]
    fn bundled_packages_declare_the_available_codec_modules()
    {
        use crate::capabilities::package_store::BuiltinCodecSpec;
        let declared = package_builtin_codecs();
        let mut exact_ids: Vec<String> = Vec::new();
        let mut families: Vec<(String, String)> = Vec::new();
        for declaration in &declared
        {
            let (module_path, contract, capabilities) = match declaration
            {
                BuiltinCodecSpec::Exact {
                    id,
                    module_path,
                    contract,
                    capabilities,
                    ..
                } =>
                {
                    exact_ids.push(id.as_str().to_string());
                    (module_path, contract, capabilities)
                }
                BuiltinCodecSpec::Family {
                    namespace,
                    suffix,
                    module_path,
                    contract,
                    capabilities,
                    ..
                } =>
                {
                    families.push((namespace.clone(), suffix.clone()));
                    (module_path, contract, capabilities)
                }
            };
            assert!(
                module_path.is_file(),
                "package codec module {} exists",
                module_path.display()
            );
            assert_eq!(contract, "1.0", "package codec module declares host contract");
            assert!(
                !capabilities.is_empty(),
                "package codec module declares its capabilities"
            );
        }
        for expected in [
            "gta-iv.pause-map",
            "gta-sa.radar-tiles",
            "gta-v.map-tiles",
            "gta-v.save",
            "saints-row-2.cts-navpoints",
            "saints-row-2.peg-pc",
            "saints-row-3.vbm-pc",
        ]
        {
            assert!(
                exact_ids.iter().any(|id| id == expected),
                "bundled package data declares codec module `{expected}`"
            );
        }
        for game in ["gta-iv", "gta-sa", "saints-row-2"]
        {
            assert!(
                families
                    .iter()
                    .any(|(namespace, suffix)| namespace == game && suffix == "-positions"),
                "bundled package data declares the {game} positions codec family"
            );
        }
    }

    #[test]
    fn codec_set_uses_only_the_host_supplied_catalog()
    {
        let empty = CodecSet::from_catalogs(&crate::capabilities::PackageCatalogs::default());
        assert!(empty.registry.item_names.is_empty());
        assert!(empty.registry.marker_patterns.is_empty());
        let catalogs = crate::capabilities::PackageCatalogs::from_platform();
        let populated = CodecSet::from_catalogs(&catalogs);
        assert!(
            !populated.registry.item_names.is_empty()
                || !populated.registry.marker_patterns.is_empty()
                || !populated.registry.map_decoders.is_empty()
        );
    }

    #[test]
    fn invalid_and_duplicate_codec_registrations_are_rejected()
    {
        let declared = package_builtin_codecs();
        let module_path = declared
            .first()
            .map(|declaration| match declaration
            {
                crate::capabilities::package_store::BuiltinCodecSpec::Exact {
                    module_path,
                    ..
                }
                | crate::capabilities::package_store::BuiltinCodecSpec::Family {
                    module_path,
                    ..
                } => module_path.clone(),
            })
            .expect("bundled packages declare codec modules");
        let mut registry = CodecRegistry::new();
        register_package_builtin_codecs(&mut registry).expect("built-in codecs register");
        let error = registry
            .register_save_decoder(
                "gta-v.save",
                Box::new(BuiltinPluginCodec::from_module(module_path.clone(), "1.0")),
            )
            .expect_err("duplicate exact registration is rejected");
        assert!(error.contains("registered twice"), "{error}");
        let error = registry
            .register_save_decoder(
                "Not A Codec Id",
                Box::new(BuiltinPluginCodec::from_module(module_path.clone(), "1.0")),
            )
            .expect_err("malformed codec id is rejected");
        assert!(error.contains("codec id"), "{error}");
        let error = registry
            .register_source_identity(
                "gta-sa.foo-positions",
                Box::new(BuiltinPluginCodec::from_module(module_path.clone(), "1.0")),
            )
            .expect_err("exact id overlapping a pattern family is rejected");
        assert!(error.contains("family"), "{error}");
        let error = registry
            .register_marker_pattern(
                "gta-sa",
                "-positions",
                Box::new(BuiltinPluginCodec::from_module(module_path.clone(), "1.0")),
            )
            .expect_err("duplicate pattern is rejected");
        assert!(error.contains("registered twice"), "{error}");
        let error = registry
            .register_marker_pattern(
                "gta-sa",
                "positions",
                Box::new(BuiltinPluginCodec::from_module(module_path, "1.0")),
            )
            .expect_err("overlapping pattern is rejected");
        assert!(error.contains("overlaps registered pattern"), "{error}");
    }
}
