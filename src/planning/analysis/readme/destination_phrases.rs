//! Where a line's payload words end and its stated destination begins.

use super::{infer_source_from_line, GameAdapterId, has_line_token, LineNeedle, infer_target_from_line};

pub(in crate::planning::analysis) const MATCH_LAST_WORDS: usize = 2;

/// Words that introduce where an instruction's content goes, in English and
/// in the Portuguese and Spanish whose install verbs the parser also reads
/// ("para a pasta do jogo", "en la carpeta del juego"). Narrower than
/// [`DESTINATION`]: "in" and "at" as often say where it comes from, and the
/// short words that are also English ("a", "no", "do") are left out.
pub(in crate::planning::analysis) const DESTINATION_MARKERS: [&str; 7] = ["to", "into", "para", "na", "em", "dentro", "en"];

/// The package folder an instruction's own line names as its payload, read
/// before the line says where the content goes ("copy the modloader folder |
/// to your GTA SA directory"), so a destination the package also ships ("to
/// the CLEO folder") is not taken for the payload.
pub(in crate::planning::analysis) fn line_named_source(line: &str, candidates: &[String], document_folder: &str) -> Option<String>
{
    let payload = line_payload(line);
    return infer_source_from_line(payload, candidates, document_folder);
}

/// The destination an instruction's own line states ("… to your GTA SA
/// directory"), when it states one. A line naming only where its content
/// comes from ("Copy the files from the data folder") states none, and its
/// destination is read from the lines around it.
pub(in crate::planning::analysis) fn line_stated_target(
    line: &str,
    source: Option<&str>,
    aliases: &[String],
    game_context: &crate::game::GameContext,
    adapter: Option<GameAdapterId>,
) -> Option<String>
{
    let names_destination = DESTINATION_MARKERS.iter().any(|needle| has_line_token(LineNeedle { line, needle }));
    if !names_destination
    {
        return None;
    }
    return infer_target_from_line(line, source, aliases, game_context, adapter);
}

/// The words of an instruction before it says where its content goes: the
/// whole line when it names no destination.
pub(in crate::planning::analysis) fn line_payload(line: &str) -> &str
{
    let destination = DESTINATION_MARKERS
        .iter()
        .filter_map(|word| {
            let needle = format!(" {word} ");
            return line.find(&needle);
        })
        .min();
    return destination.map_or(line, |position| &line[..position]);
}

pub(in crate::planning::analysis) const DESTINATION: [&str; 6] = ["to", "into", "in", "at", "inside", "within"];

pub(in crate::planning::analysis) fn is_after_destination_preposition(before: &str) -> bool
{
    // "to \"modloader\"" and "to your \"modloader\"" both name a destination;
    // a possessive or article may sit between the preposition and the name.
    let words: Vec<&str> = before.split_whitespace().collect();
    return words.iter().rev().take(MATCH_LAST_WORDS).any(|word| DESTINATION.contains(word));
}
