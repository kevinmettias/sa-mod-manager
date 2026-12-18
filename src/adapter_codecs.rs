#![cfg_attr(not(test), allow(dead_code))]
//! Code families package data cannot express (MM-D19, OD1): the interim
//! registry value the host builds at startup and passes to the generic
//! engines. There is no global or static lookup.

pub(crate) mod gta_sa;
pub(crate) mod volition_texture;
pub(crate) mod gta_v;
pub(crate) mod saints_row_2;
pub(crate) mod saints_row_3;

use crate::capabilities::world_map::MapImage;
use crate::prelude::{AppError, CodecId, Path};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// A host-side codec implementation keyed by `CodecId`. Every operation has a
/// default "not handled" result so a codec only implements what it knows.
pub(crate) trait Codec
{
    fn item_names(
        &self,
        _codec_id: &str,
        _install_root: &Path,
        _file: &str,
        _prefix: &str,
    ) -> Result<Option<Vec<(String, String)>>, AppError>
    {
        return Ok(None);
    }

    fn source_identity(
        &self,
        _codec_id: &str,
        _install_root: &Path,
        _grid: Option<[usize; 2]>,
        _name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        return Ok(None);
    }

    fn map_image(
        &self,
        _codec_id: &str,
        _install_root: &Path,
        _grid: Option<[usize; 2]>,
        _name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        return Ok(None);
    }

    fn decrypt_save(
        &self,
        _codec_id: &str,
        _install_root: &Path,
        _bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>
    {
        return Ok(None);
    }

    fn marker_positions(
        &self,
        _codec_id: &str,
        _install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        return Ok(None);
    }
}

struct GtaSaRadarCodec
{
    family: gta_sa::GtaSaCodecs,
}

impl Codec for GtaSaRadarCodec
{
    fn source_identity(
        &self,
        _codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        _name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        return self.family.radar_source_identity(install_root, grid);
    }

    fn map_image(
        &self,
        _codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        _name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        return self.family.radar_image(install_root, grid);
    }
}

struct GtaSaPositionsCodec
{
    family: gta_sa::GtaSaCodecs,
}

impl Codec for GtaSaPositionsCodec
{
    fn source_identity(
        &self,
        _codec_id: &str,
        install_root: &Path,
        _grid: Option<[usize; 2]>,
        _name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        return self.family.position_source_identity(install_root);
    }

    fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        return self.family.marker_positions(codec_id, install_root);
    }
}

struct GtaVSaveCodec
{
    family: gta_v::GtaVCodecs,
}

impl Codec for GtaVSaveCodec
{
    fn decrypt_save(
        &self,
        _codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>
    {
        return self.family.decrypt_save(install_root, bytes).map(Some);
    }
}

struct SaintsRow2CtsCodec
{
    family: saints_row_2::SaintsRow2Codecs,
}

impl Codec for SaintsRow2CtsCodec
{
    fn item_names(
        &self,
        codec_id: &str,
        install_root: &Path,
        file: &str,
        prefix: &str,
    ) -> Result<Option<Vec<(String, String)>>, AppError>
    {
        return self.family.item_names(codec_id, install_root, file, prefix);
    }

    fn source_identity(
        &self,
        _codec_id: &str,
        install_root: &Path,
        _grid: Option<[usize; 2]>,
        _name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        return self
            .family
            .file_source_identity(install_root, "cds_sr2_city.cts")
            .map(Some);
    }
}

struct SaintsRow2CdsCodec
{
    family: saints_row_2::SaintsRow2Codecs,
}

impl Codec for SaintsRow2CdsCodec
{
    fn source_identity(
        &self,
        _codec_id: &str,
        install_root: &Path,
        _grid: Option<[usize; 2]>,
        _name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        return self
            .family
            .file_source_identity(install_root, "cds_sr2_city.cts")
            .map(Some);
    }

    fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        return self.family.marker_positions(codec_id, install_root);
    }
}

struct SaintsRow2PegCodec
{
    family: saints_row_2::SaintsRow2Codecs,
}

impl Codec for SaintsRow2PegCodec
{
    fn source_identity(
        &self,
        _codec_id: &str,
        install_root: &Path,
        _grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        return self.family.texture_source_identity(install_root, name).map(Some);
    }

    fn map_image(
        &self,
        _codec_id: &str,
        install_root: &Path,
        _grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        return self.family.map_image(install_root, name);
    }
}

struct SaintsRow3VbmCodec
{
    family: saints_row_3::SaintsRow3Codecs,
}

impl Codec for SaintsRow3VbmCodec
{
    fn source_identity(
        &self,
        _codec_id: &str,
        install_root: &Path,
        _grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        return self.family.texture_source_identity(install_root, name).map(Some);
    }

    fn map_image(
        &self,
        _codec_id: &str,
        install_root: &Path,
        _grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        return self.family.map_image(install_root, name);
    }
}

/// A codec id family pattern: a namespace plus a name suffix
/// (`gta-sa.<name>-positions`).
struct CodecPattern
{
    namespace: &'static str,
    suffix: &'static str,
}

impl CodecPattern
{
    fn matches(&self, id: &CodecId) -> bool
    {
        return id.namespace() == self.namespace
            && id.name().ends_with(self.suffix)
            && id.name().len() > self.suffix.len();
    }
}

/// Typed codec implementations keyed by `CodecId`, plus pattern families for
/// ids with a shared name shape.
struct CodecRegistry
{
    exact: BTreeMap<CodecId, Box<dyn Codec>>,
    patterns: Vec<(CodecPattern, Box<dyn Codec>)>,
}

impl CodecRegistry
{
    fn new() -> Self
    {
        let mut exact: BTreeMap<CodecId, Box<dyn Codec>> = BTreeMap::new();
        let register = |map: &mut BTreeMap<CodecId, Box<dyn Codec>>, id: &str, codec: Box<dyn Codec>| {
            if let Ok(codec_id) = CodecId::parse(id)
            {
                map.insert(codec_id, codec);
            }
        };
        register(
            &mut exact,
            "gta-sa.radar-tiles",
            Box::new(GtaSaRadarCodec {
                family: gta_sa::GtaSaCodecs::new(),
            }),
        );
        register(
            &mut exact,
            "gta-v.save",
            Box::new(GtaVSaveCodec {
                family: gta_v::GtaVCodecs::new(),
            }),
        );
        register(
            &mut exact,
            "saints-row-2.cts-navpoints",
            Box::new(SaintsRow2CtsCodec {
                family: saints_row_2::SaintsRow2Codecs::new(),
            }),
        );
        register(
            &mut exact,
            "saints-row-2.cds-positions",
            Box::new(SaintsRow2CdsCodec {
                family: saints_row_2::SaintsRow2Codecs::new(),
            }),
        );
        register(
            &mut exact,
            "saints-row-2.peg-pc",
            Box::new(SaintsRow2PegCodec {
                family: saints_row_2::SaintsRow2Codecs::new(),
            }),
        );
        register(
            &mut exact,
            "saints-row-3.vbm-pc",
            Box::new(SaintsRow3VbmCodec {
                family: saints_row_3::SaintsRow3Codecs::new(),
            }),
        );
        let patterns = vec![(
            CodecPattern {
                namespace: "gta-sa",
                suffix: "-positions",
            },
            Box::new(GtaSaPositionsCodec {
                family: gta_sa::GtaSaCodecs::new(),
            }) as Box<dyn Codec>,
        )];
        return Self { exact, patterns };
    }

    fn find(&self, codec_id: &str) -> Option<&dyn Codec>
    {
        let parsed = CodecId::parse(codec_id).ok()?;
        if let Some(codec) = self.exact.get(&parsed)
        {
            return Some(codec.as_ref());
        }
        for (pattern, codec) in &self.patterns
        {
            if pattern.matches(&parsed)
            {
                return Some(codec.as_ref());
            }
        }
        return None;
    }
}

/// The codec set value passed to the capability engines.
pub(crate) struct CodecSet
{
    registry: CodecRegistry,
    external: RefCell<BTreeSet<CodecId>>,
}

impl CodecSet
{
    pub(crate) fn new() -> Self
    {
        return Self {
            registry: CodecRegistry::new(),
            external: RefCell::new(BTreeSet::new()),
        };
    }

    /// Declare a codec id a loaded package ships as an external module, so
    /// asking for it reports the missing sandbox runtime rather than an
    /// unknown codec.
    pub(crate) fn declare_external(&self, codec_id: CodecId)
    {
        self.external.borrow_mut().insert(codec_id);
    }

    fn codec_for(&self, codec_id: &str) -> Result<Option<&dyn Codec>, AppError>
    {
        if let Some(codec) = self.registry.find(codec_id)
        {
            return Ok(Some(codec));
        }
        if let Ok(parsed) = CodecId::parse(codec_id)
            && self.external.borrow().contains(&parsed)
        {
            return Err(AppError::Usage(format!(
                "codec `{codec_id}` is an external module declared by a package; this host has no sandbox runtime to execute codec modules"
            )));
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
        let Some(codec) = self.codec_for(codec_id)? else
        {
            return Ok(None);
        };
        return codec.item_names(codec_id, install_root, file, prefix);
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
        let Some(codec) = self.codec_for(codec_id)? else
        {
            return Ok(None);
        };
        return codec.source_identity(codec_id, install_root, grid, name);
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
        let Some(codec) = self.codec_for(codec_id)? else
        {
            return Ok(None);
        };
        return codec.map_image(codec_id, install_root, grid, name);
    }

    /// Decode a save body for codecs that wrap an encrypted save format.
    pub(crate) fn decrypt_save(
        &self,
        codec_id: &str,
        install_root: &Path,
        bytes: &[u8],
    ) -> Result<Option<Vec<u8>>, AppError>
    {
        let Some(codec) = self.codec_for(codec_id)? else
        {
            return Ok(None);
        };
        return codec.decrypt_save(codec_id, install_root, bytes);
    }

    /// Read marker world positions in progress-item order.
    pub(crate) fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, AppError>
    {
        let Some(codec) = self.codec_for(codec_id)? else
        {
            return Ok(None);
        };
        return codec.marker_positions(codec_id, install_root);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_package_declared_external_codec_reports_the_missing_sandbox()
    {
        let codecs = CodecSet::new();
        codecs.declare_external(CodecId::parse("seventh.save").expect("valid codec id"));
        let error = codecs
            .decrypt_save("seventh.save", Path::new("."), &[])
            .expect_err("an external codec module cannot execute in this host");
        assert!(error.to_string().contains("sandbox runtime"), "{error}");
        assert!(codecs
            .decrypt_save("unknown.save", Path::new("."), &[])
            .expect("an undeclared codec is still unknown")
            .is_none());
    }
}
