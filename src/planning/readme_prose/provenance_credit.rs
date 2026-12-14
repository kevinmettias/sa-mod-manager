//! Asset credit lines ("Model from: Forza 4") that name provenance, not an installation requirement.

pub(super) const SUBJECTS: [&str; 12] = [
    "model", "models", "texture", "textures", "sound", "sounds", "audio", "music",
    "asset", "assets", "mesh", "meshes",
];

pub(super) const PREFIXES: [&str; 3] = ["converted from ", "ported from ", "originally from "];

/// Asset credit lines ("Model from: Forza 4", "Textures are from GTA V",
/// "Converted from GTA IV") are provenance, not installation requirements.
pub(crate) fn is_provenance_credit_line(line: &str) -> bool
{
    let line = line.trim();
    if PREFIXES.iter().any(|prefix| line.starts_with(prefix))
    {
        return true;
    }
    let mut words = line.split_whitespace();
    let Some(subject) = words.next() else
    {
        return false;
    };
    let subject = subject.trim_end_matches(':').to_ascii_lowercase();
    if !SUBJECTS.contains(&subject.as_str())
    {
        return false;
    }
    let mut connector = words
        .next()
        .map(|word| word.trim_end_matches(':').to_ascii_lowercase());
    if matches!(connector.as_deref(), Some("is") | Some("are") | Some("was") | Some("were"))
    {
        connector = words
            .next()
            .map(|word| word.trim_end_matches(':').to_ascii_lowercase());
    }
    return matches!(connector.as_deref(), Some("from") | Some("by"));
}
