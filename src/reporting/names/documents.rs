//! Document file names: readmes (in several languages), changelogs, legal text and readable text documents.


/// A changelog describes what changed; it is not installation guidance, so its
/// lines are not parsed into instructions even though it ships as a text
/// document beside the readme.
pub(crate) fn is_change_log_name(name: &str) -> bool
{
    let lower = name.trim().to_ascii_lowercase();
    return lower.contains("changelog")
        || lower.contains("change log")
        || lower.contains("patch notes")
        || lower.contains("release notes")
        || lower.contains("version history");
}

pub(crate) fn is_readme_name(name: &str) -> bool
{
    // Lowercased beyond ASCII: `Инструкция` is matched as `инструкция`.
    let lower = name.trim().to_lowercase();
    // License text is never installation guidance. GPL prose contains both
    // "installation" and "incompatible", so reading it as a readme invents
    // requirements and conflicts the author never wrote.
    if is_legal_document_name(&lower)
    {
        return false;
    }
    // A readme is a text document. A binary payload whose name happens to
    // contain "install" (e.g. `Install.oiv`, `Install.dll`) must not be
    // swallowed as documentation; it is the payload and must surface as a
    // manual step instead.
    let extension = lower.rsplit_once('.').map(|(_, extension)| extension);
    if extension.is_some_and(|extension| !is_text_document_extension(extension))
    {
        return false;
    }
    return lower.contains("readme")
        || lower.contains("read me")
        || lower.contains("read-me")
        || lower.contains("leiame")
        || lower.contains("leia me")
        || lower.contains("leia-me")
        || lower.contains("install")
        || lower.contains("instruction")
        || is_localized_readme_name(&lower)
        || lower.contains("changelog")
        || lower.contains("compatibility")
        // Packages often ship the author's incompatibility list as its own
        // document (`Incompatible Mods.txt`, `Incompatibilities.txt`); it is
        // guidance, not payload.
        || lower.contains("incompatib")
        // A standalone "read" is instructions too: real packages name their
        // critical notes `ENB Files (READ or nothing will work!).txt`.
        || lower
            .split(|character: char| !character.is_alphanumeric())
            .any(|word| word == "read")
        || lower.contains("bugs")
        || lower.contains("misc")
        || lower.ends_with(".url");
}

/// Extensions whose files are read as text: the document formats the readme
/// parser understands, plus plain-text notes.
pub(super) fn is_text_document_extension(extension: &str) -> bool
{
    // extension-vocabulary: allow: generic plain-text and document formats the readme parser reads
    return matches!(
        extension,
        "txt" | "text" | "md" | "markdown" | "rtf" | "html" | "htm" | "nfo" | "url"
    );
}

/// Whether a lowercased name is a readme or install notes in a language mods
/// ship in besides English and Portuguese (`Leia-me` above).
pub(super) fn is_localized_readme_name(lower: &str) -> bool
{
    return LOCALIZED_README_WORDS.iter().any(|word| lower.contains(word));
}

/// Readme and instruction words, lowercased: Russian (Инструкция, Установка,
/// Прочти, Читать), Spanish (Léeme, Instrucciones), German (Liesmich), French
/// (Lisez-moi), Italian (Leggimi), Polish (Przeczytaj, Instrukcja), Portuguese
/// instructions (Instruções) and Turkish (Beni oku).
pub(super) const LOCALIZED_README_WORDS: [&str; 18] = [
    "инструкц", "установк", "прочти", "прочитай", "читать", "читай", "léeme", "leeme", "instrucc",
    "liesmich", "lies mich", "lisez-moi", "lisezmoi", "leggimi", "przeczytaj", "instrukcj", "instruç", "beni oku",
];

/// Whether a file name is a text document the readme scanner can read. Used to
/// probe documents whose names carry no readme keyword.
pub(crate) fn is_text_document_name(name: &str) -> bool
{
    let lower = name.trim().to_ascii_lowercase();
    let extension = lower.rsplit_once('.').map(|(_, extension)| extension);
    return extension.is_some_and(is_text_document_extension);
}

/// Legal text a package ships beside its payload (GNU GPL, EULA, COPYING).
/// These files describe distribution rights, not installation, so no readme
/// rule may treat their prose as instructions.
pub(crate) fn is_legal_document_name(name: &str) -> bool
{
    let lower = name.trim().to_ascii_lowercase();
    let stem = lower
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(&lower);
    return stem
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .any(is_legal_file_token);
}

pub(super) fn is_legal_file_token(token: &str) -> bool
{
    return token.starts_with("licens") || token.starts_with("licenc")
        || token == "copying"
        || token == "copyright"
        || token == "eula"
        || token == "agpl"
        || token == "lgpl"
        || token == "gpl"
        || token.starts_with("gplv");
}
