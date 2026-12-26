//! Typed access to the neutral facts a `diagnose` request carries.

use sa_mod_manager_file_system::sandbox_fs as fs;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(crate) fn text<'a>(value: &'a Value, key: &str) -> &'a str
{
    return optional_text(value, key).unwrap_or_default();
}

pub(crate) fn optional_text<'a>(value: &'a Value, key: &str) -> Option<&'a str>
{
    return value.get(key).and_then(Value::as_str);
}

pub(crate) fn flag(value: &Value, key: &str) -> bool
{
    return value.get(key).and_then(Value::as_bool).unwrap_or(false);
}

pub(crate) fn number(value: &Value, key: &str) -> u64
{
    return value.get(key).and_then(Value::as_u64).unwrap_or(0);
}

/// The entries of a list, or none when the field is absent or not a list.
pub(crate) fn items<'a>(value: &'a Value, key: &str) -> &'a [Value]
{
    return value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
}

pub(crate) fn strings(value: &Value, key: &str) -> Vec<String>
{
    return items(value, key)
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
}

/// One request's facts.
pub(crate) struct Facts<'a>
{
    request: &'a Value,
}

impl<'a> Facts<'a>
{
    pub(crate) fn new(request: &'a Value) -> Self
    {
        return Self { request };
    }

    /// Resolve the request's absolute paths against the folder the host lets
    /// this module read.
    pub(crate) fn configure_sandbox(&self)
    {
        let root = text(self.request, "root");
        if !root.is_empty()
        {
            fs::configure_root(Path::new(root));
        }
    }

    pub(crate) fn path(&self, key: &str) -> PathBuf
    {
        return PathBuf::from(text(self.request, key));
    }

    pub(crate) fn text(&self, key: &str) -> &'a str
    {
        return text(self.request, key);
    }

    pub(crate) fn strings(&self, key: &str) -> Vec<String>
    {
        return strings(self.request, key);
    }

    pub(crate) fn items(&self, key: &str) -> &'a [Value]
    {
        return items(self.request, key);
    }

    /// A nested table of facts; every field of an absent one reads as empty.
    pub(crate) fn section(&self, key: &str) -> &'a Value
    {
        return self.request.get(key).unwrap_or(&Value::Null);
    }

    /// One list field gathered from every variant of the install.
    pub(crate) fn variant_strings(&self, key: &str) -> Vec<String>
    {
        return self
            .items("variants")
            .iter()
            .flat_map(|variant| return strings(variant, key))
            .collect();
    }

    /// The runtime that uses a host mechanism, with that mechanism's facts.
    pub(crate) fn runtime_with(&self, capability: &str) -> Option<&'a Value>
    {
        return self.items("runtimes").iter().find(|runtime| {
            return items(runtime, "capabilities")
                .iter()
                .any(|declared| return declared.as_str() == Some(capability));
        });
    }

    /// The host's hint naming imported mods that provide one of these files.
    pub(crate) fn hint(&self, names: &[&str]) -> Option<String>
    {
        return optional_text(self.section("hints"), &names.join("|")).map(str::to_string);
    }
}
