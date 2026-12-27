//! Cues in a readme line: install verbs, section headings, optional and skip markers, and generic modding guidance.

use super::{has_line_token, LineNeedle, has_cyrillic_install_verb, has_localized_conditional_offer, localized_optional_start};

pub(in crate::planning::analysis) const SHORT_LINE_WORD_LIMIT: usize = 3;

pub(in crate::planning::analysis) fn is_readme_section_heading(line: &str) -> bool
{
    // "Optional files:" heads a section; "2. (Optional) Copy the HD folder"
    // is a step, and a heading is never read as one.
    let optional_heading = has_line_token(LineNeedle { line, needle: "optional" }) && !has_install_verb(line);
    return is_install_section_heading(line)
        || optional_heading
        || has_line_token(LineNeedle { line, needle: "requirements" })
        || has_line_token(LineNeedle { line, needle: "requirement" })
        || has_line_token(LineNeedle { line, needle: "compatibility" })
}

pub(in crate::planning::analysis) fn has_install_verb(line: &str) -> bool
{
    return [
        "copy",
        "copied",
        "copying",
        "put",
        "paste",
        "place",
        "placed",
        "move",
        "moved",
        "extract",
        "extracted",
        "unpack",
        "unpacked",
        "unzip",
        "unzipped",
        "drag",
        "drop",
        "transfer",
        "install",
        // "Replace handling.dat in your common/data folder": a readme that
        // overwrites a game file says where the copy goes, as "copy" does.
        "replace",
        "overwrite",
        "copiar",
        "copie",
        // Portuguese and Spanish readmes (two of the language packs) say
        // "coloque/jogue a pasta na pasta modloader" and "pega/pon la carpeta
        // en modloader" far more often than "copie".
        "copia",
        "coloque",
        "coloca",
        "jogue",
        "cole",
        "mova",
        "extraia",
        "substitua",
        "pega",
        "pegue",
        "pon",
        "ponga",
        "mueve",
        "mueva",
        "extrae",
        "reemplaza",
        "reemplace",
        "skopiuj",
        "skopiruyte",
        "instalar",
        "instalacja",
        "ustanovka",
    ]
    .iter()
    .any(|word| has_line_token(LineNeedle { line, needle: word }))
        || has_cyrillic_install_verb(line)
}

pub(in crate::planning::analysis) fn is_install_section_heading(line: &str) -> bool
{
    let words = line.split_whitespace().count();
    return words <= SHORT_LINE_WORD_LIMIT
        && (has_line_token(LineNeedle { line, needle: "install" })
            || has_line_token(LineNeedle { line, needle: "installation" })
            || has_line_token(LineNeedle { line, needle: "manual" }))
}

/// `declared_phrases` are the game's own, such as the name of an overhaul only
/// some players use.
pub(in crate::planning::analysis) fn has_optional_marker(line: &str, declared_phrases: &[String]) -> bool
{
    return has_line_token(LineNeedle { line, needle: "optional" })
        || has_line_token(LineNeedle { line, needle: "bonus" })
        || declared_phrases.iter().any(|phrase| return line.contains(phrase.as_str()))
        || line.contains("compatibility patch")
        || line.contains("if you want")
        || has_localized_conditional_offer(line)
        || localized_optional_start(line).is_some()
}

pub(in crate::planning::analysis) fn has_skip_install_marker(line: &str) -> bool
{
    return line.contains("do not install")
        || line.contains("dont install")
        || line.contains("do not copy")
        || line.contains("dont copy")
        // Negated placement: "cannot be installed on ModLoader" states where a
        // file must NOT go and must never become a copy root.
        || line.contains("cant be installed")
        || line.contains("can't be installed")
        || line.contains("cannot be installed")
        || line.contains("should not be installed")
        || line.contains("nao pode ser instalado")
        || line.contains("não pode ser instalado")
}

/// Whether a line speaks of a file of one of the extensions, as in "select the
/// oiv file".
fn has_installer_file_mention(line: &str, installer_extensions: &[String]) -> bool
{
    return installer_extensions.iter().any(|extension| {
        let phrase = format!("{extension} file");
        return line.match_indices(&phrase).any(|(start, _)| {
            return !line[..start].ends_with(|character: char| return character.is_alphanumeric());
        });
    });
}

/// Generic modding guidance ("how to install a CLEO mod", "CLEO mods can be
/// installed in either place") describes possibilities, not this package's
/// layout. Treating it as an instruction rewrites real plans, so it is not an
/// instruction at all. `installer_extensions` are those of the packages the
/// game's own tool applies.
pub(in crate::planning::analysis) fn has_generic_install_guidance(line: &str, installer_extensions: &[String]) -> bool
{
    return line.contains("how to install")
        || line.contains("install instructions")
        || line.contains("install option")
        || line.contains("installation option")
        // An archive editor's file-picker workflow is not a package copy.
        || has_installer_file_mention(line, installer_extensions)
        || line.contains("package installer")
        || line.contains("reverse manual install")
        // "Extract X to your desktop" edits a game file outside the manager.
        || line.contains("your desktop")
        // An interactive installer's own menu prose is not a step list.
        || line.contains("select your mods")
        || line.contains("typing in the number")
        || line.contains("installation instructions")
        || line.contains("install guide")
        || line.contains("installation guide")
        || line.contains("como instalar")
        || line.contains("when installing a")
        || line.contains("ao instalar")
        || line.contains("can be installed in")
        || line.contains("pode ser instalado")
        || line.contains("prefer to include")
        || line.contains("prefira incluir")
        || line.contains("preferably install")
        // A loader's own description/usage prose teaches how to install *any*
        // mod, not how to install this package: "easy way to install and
        // uninstall your modifications", "the usage is simple", "to install a
        // mod in Mod Loader".
        || line.contains("install and uninstall")
        || line.contains("instalar e desinstalar")
        || line.contains("install a mod")
        || line.contains("instalar um mod")
        || line.contains("usage is simple")
        || line.contains("deseja instalar")
}

/// A sentence choosing between quoted alternatives ("Extract the "2K" or "4K"
/// folder") must keep the alternative grouping; an "and" list is cumulative
/// ("Extract the "CLEO" and "modloader" folders to your GTA SA folder").
pub(in crate::planning::analysis) fn has_alternative_list_instruction(text: &str) -> bool
{
    let lowered = format!(" {} ", text.to_ascii_lowercase());
    return lowered.contains(" or ") || lowered.contains(" ou ");
}

/// A line telling the reader to run a batch/shell installer is a manual step,
/// not a copy: the manager never runs scripts, and the "install" in
/// `INSTALL - EHI.bat` must not be read as an install verb.
pub(in crate::planning::analysis) fn has_runnable_installer_name(original: &str, normalized: &str) -> bool
{
    let runs = ["run", "execute", "executar", "ejecutar"]
        .iter()
        .any(|word| has_line_token(LineNeedle { line: normalized, needle: word }));
    let lower = original.to_ascii_lowercase();
    let names_script = [".bat", ".cmd", ".ps1", ".sh"]
        .iter()
        .any(|extension| lower.contains(extension));
    return runs && names_script;
}
