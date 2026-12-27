//! `codecs.toml`: the readers and writers of the game's own file formats.
//!
//! A codec belongs to the package that declares it and to the packages that
//! depend on that one. Within that group an id has one owner; what an unrelated
//! package declares neither helps nor hurts.

use super::{
    KnownFields, LoadedPackage, parse_known_fields, required_text, string_list, validate_relative_destination,
};
use crate::prelude::*;
use sa_mod_manager_plugin_contract::{CodecOperation, MODULE_CONTRACT, MODULE_HEADER};

/// The ids one codec answers for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CodecIds
{
    One(CodecId),
    /// Every `<namespace>.<name><suffix>`, such as one id per checklist category.
    Family
    {
        namespace: String,
        suffix: String,
    },
}

impl CodecIds
{
    pub(crate) fn contain(&self, id: &CodecId) -> bool
    {
        return match self
        {
            Self::One(own) => own == id,
            Self::Family { namespace, suffix } =>
            {
                id.namespace() == namespace.as_str()
                    && id.name().strip_suffix(suffix.as_str()).is_some_and(|name| return !name.is_empty())
            }
        };
    }

    fn overlap(&self, other: &Self) -> bool
    {
        return match (self, other)
        {
            (Self::One(id), ids) | (ids, Self::One(id)) => ids.contain(id),
            (
                Self::Family { namespace, suffix },
                Self::Family { namespace: other_namespace, suffix: other_suffix },
            ) =>
            {
                namespace == other_namespace
                    && (suffix.ends_with(other_suffix.as_str()) || other_suffix.ends_with(suffix.as_str()))
            }
        };
    }
}

impl std::fmt::Display for CodecIds
{
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        return match self
        {
            Self::One(id) => write!(formatter, "`{id}`"),
            Self::Family { namespace, suffix } => write!(formatter, "`{namespace}.*{suffix}`"),
        };
    }
}

/// One codec a package declares: a sandboxed module, the ids it answers for and
/// what it can be asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodecSpec
{
    pub(crate) ids: CodecIds,
    /// As the package writes it, relative to its folder.
    pub(crate) module: String,
    /// The module file, checked when the package was loaded.
    pub(crate) module_path: PathBuf,
    /// The contract version the module was written against.
    pub(crate) contract: String,
    pub(crate) operations: Vec<CodecOperation>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct CodecsSpec
{
    pub(crate) codecs: Vec<CodecSpec>,
}

impl CodecsSpec
{
    /// Every pair that answers for the same id, as a reason to refuse them.
    pub(super) fn overlaps(&self) -> Vec<String>
    {
        let mut reasons = Vec::new();
        for (place, codec) in self.codecs.iter().enumerate()
        {
            for earlier in self.codecs.iter().take(place).filter(|earlier| return earlier.ids.overlap(&codec.ids))
            {
                reasons.push(if earlier.ids == codec.ids
                {
                    format!("codec {} is declared twice", codec.ids)
                }
                else
                {
                    format!("codecs {} and {} answer for the same id", earlier.ids, codec.ids)
                });
            }
        }
        return reasons;
    }
}

/// Add the codecs of the packages this one depends on. One that comes in by two
/// ways is there once; two different ones for the same id stay, for
/// [`CodecsSpec::overlaps`] to refuse.
pub(super) fn merge_codecs_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    for codec in dependencies.iter().filter_map(|dependency| return dependency.codecs.as_ref()).flat_map(|spec| return &spec.codecs)
    {
        let own = resolved.codecs.get_or_insert_default();
        if !own.codecs.contains(codec)
        {
            own.codecs.push(codec.clone());
        }
    }
}

/// Whether the file starts as every WebAssembly 1.0 module does.
pub(super) fn is_webassembly_binary(path: &Path) -> Result<bool, String>
{
    use std::io::Read;
    let mut file = fs::File::open(path)
        .map_err(|err| format!("open {}: {err}", path.display()))?;
    let mut header = [0u8; MODULE_HEADER.len()];
    return match file.read_exact(&mut header)
    {
        Ok(()) => Ok(header == MODULE_HEADER),
        // A file shorter than the header is not a module.
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(err) => Err(format!("read {}: {err}", path.display())),
    };
}

/// Every field this file may have. `builtin` and `capabilities` are the older
/// names of `codec` and `operations`.
const FIELDS: &KnownFields = &[
    ("", &["codec", "builtin"]),
    ("codec", &["id", "namespace", "suffix", "module", "contract", "operations", "capabilities"]),
    ("builtin", &["id", "namespace", "suffix", "module", "contract", "operations", "capabilities"]),
];

pub(super) fn parse_codecs_spec(directory: &Path, path: &Path) -> Result<CodecsSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let mut codecs = Vec::new();
    for field in ["codec", "builtin"]
    {
        let Some(value) = root.get(field) else
        {
            continue;
        };
        let entries = value
            .as_array()
            .ok_or_else(|| return format!("{} field `{field}` must be an array of tables", path.display()))?;
        for entry in entries
        {
            let table = entry
                .as_table()
                .ok_or_else(|| return format!("{} has a codec that is not a table", path.display()))?;
            codecs.push(parse_codec(directory, table)?);
        }
    }
    let spec = CodecsSpec { codecs };
    if let Some(reason) = spec.overlaps().into_iter().next()
    {
        return Err(reason);
    }
    return Ok(spec);
}

fn parse_codec(directory: &Path, table: &toml::Table) -> Result<CodecSpec, String>
{
    let ids = parse_ids(table)?;
    let module = required_text(table, "module")?.replace('\\', "/");
    validate_relative_destination("codec", &module)?;
    let module_path = directory.join(&module);
    if !module_path.is_file()
    {
        return Err(format!("codec {ids} module `{module}` is not a file in the package"));
    }
    if !is_webassembly_binary(&module_path)?
    {
        return Err(format!("codec {ids} module `{module}` is not a WebAssembly 1.0 binary"));
    }
    let contract = required_text(table, "contract")?.to_string();
    MODULE_CONTRACT.check(&contract).map_err(|reason| return format!("codec {ids} {reason}"))?;
    let operations = parse_operations(&ids, table)?;
    return Ok(CodecSpec { ids, module, module_path, contract, operations });
}

fn parse_ids(table: &toml::Table) -> Result<CodecIds, String>
{
    let is_family = table.contains_key("namespace") || table.contains_key("suffix");
    if table.contains_key("id")
    {
        if is_family
        {
            return Err("a codec has either `id`, or `namespace` and `suffix`".to_string());
        }
        let id = CodecId::parse(required_text(table, "id")?).map_err(|reason| return format!("codec {reason}"))?;
        return Ok(CodecIds::One(id));
    }
    if !is_family
    {
        return Err("a codec needs an `id`, or `namespace` and `suffix` for a family of ids".to_string());
    }
    let namespace = required_text(table, "namespace")?.to_string();
    let suffix = required_text(table, "suffix")?.to_string();
    // A family is valid when the ids it stands for are.
    CodecId::parse(&format!("{namespace}.name{suffix}"))
        .map_err(|reason| return format!("codec family `{namespace}.*{suffix}`: {reason}"))?;
    return Ok(CodecIds::Family { namespace, suffix });
}

fn parse_operations(ids: &CodecIds, table: &toml::Table) -> Result<Vec<CodecOperation>, String>
{
    let field = if table.contains_key("capabilities") { "capabilities" } else { "operations" };
    let known = || {
        return CodecOperation::ALL.map(|operation| return format!("`{operation}`")).join(", ");
    };
    let mut operations = Vec::new();
    for name in string_list(table, field)?
    {
        let operation = CodecOperation::from_id(&name)
            .ok_or_else(|| return format!("codec {ids} has the unknown operation `{name}`; there are {}", known()))?;
        if operations.contains(&operation)
        {
            return Err(format!("codec {ids} lists the operation `{operation}` twice"));
        }
        operations.push(operation);
    }
    if operations.is_empty()
    {
        return Err(format!("codec {ids} lists no `operations`; there are {}", known()));
    }
    return Ok(operations);
}
