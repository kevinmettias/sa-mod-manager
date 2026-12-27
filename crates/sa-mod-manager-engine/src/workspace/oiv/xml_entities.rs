//! Escaping and decoding the predefined XML entities in package paths and metadata.

pub(super) fn xml_escape(value: &str) -> String
{
    return value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
}

/// Decode the predefined XML entities a writer escapes into attribute values
/// and element text, so a destination read back names the real file
/// (`Drum & Bass.wav`, not `Drum &amp; Bass.wav`). `&amp;` is replaced last so
/// a doubly escaped sequence decodes exactly one level, matching XML rules;
/// numeric character references are left as written because writers do not
/// emit them for package paths.
pub(super) fn xml_unescape(value: &str) -> String
{
    if !value.contains('&')
    {
        return value.to_string();
    }
    return value
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
}
