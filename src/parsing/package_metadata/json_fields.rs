//! Readers for version, author and text values in JSON metadata manifests.

pub(super) fn metadata_version_text(value: &serde_json::Value) -> Option<String>
{
    if let Some(text) = value.as_str()
    {
        return Some(text.to_string());
    }
    if let Some(number) = value.as_number()
    {
        return Some(number.to_string());
    }
    let array = value.as_array()?;
    let parts: Vec<String> = array.iter().filter_map(metadata_version_text).collect();
    return (!parts.is_empty()).then(|| parts.join(", "));
}

pub(super) fn json_authors(value: Option<&serde_json::Value>) -> Option<String>
{
    let authors: Vec<String> = value
        .and_then(serde_json::Value::as_array)?
        .iter()
        .filter_map(|author| {
            author
                .as_str()
                .map(str::to_string)
                .or_else(|| author.get("name").and_then(serde_json::Value::as_str).map(str::to_string))
        })
        .filter(|author| !author.trim().is_empty())
        .collect();
    return if authors.is_empty() {
        None
    } else {
        Some(authors.join(", "))
    };
}

pub(super) fn json_text_value(value: &serde_json::Value) -> Option<String>
{
    if let Some(text) = value.as_str()
    {
        return Some(text.to_string());
    }
    return value
        .get("text")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}
