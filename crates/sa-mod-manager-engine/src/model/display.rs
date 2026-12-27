// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// A numeric id token has at least eight digits; a summary ends at the first
/// sentence once one third of its budget is spent.
const MIN_ID_DIGITS: usize = 8;
const SENTENCE_EARLY_FRACTION: usize = 3;

/// Provider-supplied presentation metadata for one mod. It is a cache, not mod
/// identity: `mod.json` stays authoritative for install behaviour, and the
/// importer may regenerate its identity fields on re-import. A user override in
/// `ModMeta` always wins over this record.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModDisplayRecord
{
    pub title: Option<String>,
    pub author: Option<String>,
    pub version: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub page_url: Option<String>,
    /// Nexus identity inferred from a Vortex filename or supplied explicitly;
    /// used to refresh the hosted record later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nexus_domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nexus_mod_id: Option<u64>,
    /// `nexus`, `github`, `package`, `readme` or `derived`.
    pub source_kind: String,
    /// Identity of the fetched payload (source id + version), so an unchanged
    /// hosted page is not queried twice.
    pub(crate) fingerprint: Option<String>,
    pub(crate) fetched_unix: u64,
    pub thumbnail: Option<DisplayThumbnail>,
    /// True when this record was built only from local package content.
    pub(crate) local_only: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayThumbnail
{
    /// Path relative to the game state root, e.g. `cache/thumbnails/<id>.png`.
    pub file: String,
    pub width: u32,
    pub height: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) origin_url: Option<String>,
    /// `package`, `readme`, `nexus` or `manual`.
    pub source: String,
    /// Local source path for a package/readme image, so a refresh can skip an
    /// unchanged candidate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_path: Option<String>,
}

/// The merged view the UI and CLI render: user override, then provider record,
/// then the mod's own config/name, then a readable form of the id.
#[derive(Clone, Debug, Default, Serialize)]
pub struct EffectiveDisplay
{
    pub title: String,
    pub author: Option<String>,
    pub version: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub page_url: Option<String>,
    pub thumbnail_path: Option<PathBuf>,
    /// `manual`, `nexus`, `github`, `package`, `readme`, `config` or `derived`.
    pub title_source: String,
}

/// Turn a generated id or archive stem into something readable without
/// pretending it is the hosted page title. Numeric archive/Nexus prefixes and
/// long numeric tokens are noise, not names.
pub fn humanize_mod_name(raw: &str) -> String
{
    let mut value = raw.trim().to_string();
    if value.is_empty()
    {
        return value;
    }
    let without_prefix = strip_leading_numeric_prefix(&value);
    value = without_prefix;
    let mut words: Vec<String> = Vec::new();
    for token in split_name_tokens(&value)
    {
        let token = token.trim();
        if token.is_empty()
        {
            continue;
        }
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if token.chars().all(|character| character.is_ascii_digit()) && token.len() >= MIN_ID_DIGITS
        {
            continue;
        }
        words.push(title_case_token(token));
    }
    let result = words.join(" ");
    return if result.trim().is_empty() {
        humanize_mod_name_fallback(raw)
    } else {
        result.trim().to_string()
    };
}

fn strip_leading_numeric_prefix(value: &str) -> String
{
    let digits = value
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .count();
    if digits == 0
    {
        return value.to_string();
    }
    let suffix = &value[digits..];
    // `90s_atmosphere` is a name; `1490184569_RagDoll` is an archive id.
    if suffix
        .chars()
        .next()
        .is_some_and(|character| character.is_alphanumeric())
    {
        return value.to_string();
    }
    let rest = suffix.trim_start_matches(['_', '-', '.', ' ']);
    return if rest.is_empty() {
        value.to_string()
    } else {
        rest.to_string()
    };
}

/// Split on separators and camel-case boundaries while keeping version-like
/// dotted numbers (`v5.1.2`) intact.
fn split_name_tokens(value: &str) -> Vec<String>
{
    let characters: Vec<char> = value.chars().collect();
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    for (index, character) in characters.iter().enumerate()
    {
        let previous = index
            .checked_sub(1)
            .and_then(|before| characters.get(before))
            .copied();
        let next = index
            .checked_add(1)
            .and_then(|after| characters.get(after))
            .copied();
        let is_version_dot = *character == '.'
            && previous.is_some_and(|previous| previous.is_ascii_digit())
            && next.is_some_and(|next| next.is_ascii_digit());
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if character.is_whitespace() || *character == '_' || (*character == '.' && !is_version_dot)
        {
            push_token(&mut tokens, &mut current);
            continue;
        }
        if *character == '-'
        {
            push_token(&mut tokens, &mut current);
            continue;
        }
        let camel_boundary = previous.is_some_and(|previous| {
            previous.is_ascii_lowercase() && character.is_ascii_uppercase()
        }) || (previous.is_some_and(|previous| previous.is_ascii_uppercase())
            && character.is_ascii_uppercase()
            && next.is_some_and(|next| next.is_ascii_lowercase()));
        if camel_boundary
        {
            push_token(&mut tokens, &mut current);
        }
        current.push(*character);
    }
    push_token(&mut tokens, &mut current);
    return tokens;
}

fn push_token(tokens: &mut Vec<String>, current: &mut String)
{
    let trimmed = current.trim();
    if !trimmed.is_empty()
    {
        tokens.push(trimmed.to_string());
    }
    current.clear();
}

fn title_case_token(token: &str) -> String
{
    let lower = token.to_lowercase();
    // A name often says which game a mod came from, so the words of every
    // loaded game count, whichever game the mod is installed for.
    let overlay = crate::capabilities::vocabulary::graphics_overlays()
        .iter()
        .find(|overlay| return overlay.name.eq_ignore_ascii_case(&lower))
        .map(|overlay| return overlay.name.as_str());
    if let Some(acronym) = overlay
        .or_else(|| return crate::settings::declared_acronym(&lower))
        .or_else(|| return known_acronym(&lower))
    {
        return acronym.to_string();
    }
    if crate::declared_names::plugin_extensions().contains(&lower)
    {
        return lower.to_uppercase();
    }
    let mut characters = token.chars();
    let Some(first) = characters.next()
    else
    {
        return String::new();
    };
    let rest = characters.as_str();
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if token.chars().count() > 1 && rest.chars().all(|character| character.is_ascii_uppercase())
    {
        return token.to_string();
    }
    return format!("{}{}", first.to_uppercase(), rest);
}

/// Acronyms of PC games and their mods in general; a game's own come from its
/// package.
fn known_acronym(lower: &str) -> Option<&'static str>
{
    // dispatch-table: allow: presentation acronym expansion table
    return match lower
    {
        "hd" => Some("HD"),
        "dlc" => Some("DLC"),
        "hud" => Some("HUD"),
        "ui" => Some("UI"),
        "ai" => Some("AI"),
        "ped" => Some("Ped"),
        "lod" => Some("LOD"),
        "dxvk" => Some("DXVK"),
        _ => None,
    };
}

fn humanize_mod_name_fallback(raw: &str) -> String
{
    let cleaned = raw.replace(['_', '-', '.'], " ");
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    return if cleaned.is_empty() { raw.to_string() } else { cleaned };
}

/// Undo the common mix-up in old readmes and hosted pages: UTF-8 text decoded
/// as Windows-1252 or Latin-1 and saved again, so a curly quote reads as `â`,
/// `€` and `™`. Legitimate text (for example `café` or `5 €`) does not form
/// valid UTF-8 when its characters are narrowed to those bytes, so it is left
/// untouched.
pub fn repair_mojibake(text: &str) -> String
{
    // Windows-1252 holds every Latin-1 byte as well, so both mix-ups narrow back.
    let Ok(bytes) = encode_text_strict(text, TextEncoding::Windows1252)
    else
    {
        return text.to_string();
    };
    if let Ok(repaired) = String::from_utf8(bytes)
        && repaired != text
        && !repaired.is_ascii()
    {
        return repaired;
    }
    return text.to_string();
}

/// Strip the lightweight markup hosted descriptions use (BBCode and simple
/// HTML) so the manager can show readable text without an HTML renderer.
pub(crate) fn strip_display_markup(text: &str) -> String
{
    let repaired = repair_mojibake(text);
    let text = repaired.as_str();
    let mut without_images = String::with_capacity(text.len());
    let mut rest = text;
    loop
    {
        if has_ignore_ascii_case_prefix(rest, "[img")
            && let Some(after_image) = find_ignore_ascii_case(rest, "[/img]")
                .and_then(|end| rest.get(end..))
                .and_then(|closing| closing.get("[/img]".len()..))
        {
            rest = after_image;
            continue;
        }
        let mut characters = rest.chars();
        let Some(character) = characters.next()
        else
        {
            break;
        };
        without_images.push(character);
        rest = characters.as_str();
    }
    let mut cleaned = String::with_capacity(without_images.len());
    let mut in_bracket_tag = false;
    let mut in_angle_tag = false;
    for character in without_images.chars()
    {
        match character
        {
            '[' => in_bracket_tag = true,
            ']' if in_bracket_tag => in_bracket_tag = false,
            '<' => in_angle_tag = true,
            '>' if in_angle_tag => in_angle_tag = false,
            _ if in_bracket_tag || in_angle_tag => {}
            _ => cleaned.push(character),
        }
    }
    cleaned = decode_entities(&cleaned);
    cleaned = cleaned.replace("\r\n", "\n").replace('\r', "\n");
    let mut result = String::with_capacity(cleaned.len());
    let mut last_was_space = false;
    for character in cleaned.chars()
    {
        if character == '\n'
        {
            result.push('\n');
            last_was_space = true;
            continue;
        }
        if character.is_whitespace()
        {
            if !last_was_space
            {
                result.push(' ');
                last_was_space = true;
            }
            continue;
        }
        result.push(character);
        last_was_space = false;
    }
    return trim_blank_lines(&result);
}

fn has_ignore_ascii_case_prefix(value: &str, prefix: &str) -> bool
{
    return value
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix));
}

fn find_ignore_ascii_case(value: &str, needle: &str) -> Option<usize>
{
    let lower_value = value.to_ascii_lowercase();
    let lower_needle = needle.to_ascii_lowercase();
    return lower_value.find(&lower_needle);
}

fn decode_entities(text: &str) -> String
{
    let mut result = text.to_string();
    for (entity, replacement) in [
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&nbsp;", " "),
    ]
    {
        result = result.replace(entity, replacement);
    }
    return result;
}

fn trim_blank_lines(text: &str) -> String
{
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut collapsed: Vec<&str> = Vec::new();
    let mut previous_blank = true;
    for line in lines
    {
        let blank = line.trim().is_empty();
        if blank && previous_blank
        {
            continue;
        }
        collapsed.push(line);
        previous_blank = blank;
    }
    return collapsed.join("\n").trim().to_string();
}

/// First sentence(s) that fit `max` characters, with an ellipsis when the text
/// continues. Used for the one-line summary and tooltips.
pub fn summarize_text(text: &str, max: usize) -> String
{
    let cleaned = strip_display_markup(text);
    let cleaned = cleaned.trim();
    if cleaned.is_empty()
    {
        return String::new();
    }
    if cleaned.chars().count() <= max
    {
        return cleaned.to_string();
    }
    let characters: Vec<char> = cleaned.chars().collect();
    for (index, character) in characters.iter().enumerate().take(max)
    {
        let taken = index.saturating_add(1);
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if matches!(character, '.' | '!' | '?')
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && characters.get(taken).is_none_or(|next| next.is_whitespace())
            && taken >= max / SENTENCE_EARLY_FRACTION
        {
            return characters.iter().take(taken).collect::<String>().trim().to_string();
        }
    }
    let byte_cut = characters
        .iter()
        .take(max)
        .map(|character| character.len_utf8())
        .sum::<usize>();
    let mut cut = byte_cut;
    if let Some(space) = cleaned[..cut].rfind(char::is_whitespace)
    {
        cut = space;
    }
    let mut result = cleaned[..cut].trim_end_matches([' ', '.', ',', ';', ':']).to_string();
    result.push('…');
    return result;
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the summary under judgment is what this names.
    const SAMPLE_MAX_CHARS: usize = 30;

    #[test]
    fn humanizes_archive_ids_and_camel_case()
    {
        assert_eq!(humanize_mod_name("1490184569_RagDollPhysics"), "Rag Doll Physics");
        assert_eq!(humanize_mod_name("console.anims"), "Console Anims");
        assert_eq!(humanize_mod_name("100_storyline_improvement"), "Storyline Improvement");
        assert_eq!(humanize_mod_name("sr2_fullmodpack"), "SR2 Fullmodpack");
        assert_eq!(
            humanize_mod_name("90s_atmosphere_weapons_pack_reborn"),
            "90s Atmosphere Weapons Pack Reborn"
        );
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            humanize_mod_name("GTAIV.EFLC.FusionFix-v5.1.2"),
            "GTA IV EFLC Fusion Fix V5.1.2"
        );
    }

    #[test]
    fn strips_a_leading_numeric_prefix_but_keeps_a_real_name()
    {
        assert_eq!(humanize_mod_name("12345678_gameplay_fix"), "Gameplay Fix");
        assert_eq!(humanize_mod_name("gameplay_fix"), "Gameplay Fix");
    }

    #[test]
    fn collapses_display_markup()
    {
        let text = "[b]Bold[/b] and [url=https://example.com]a link[/url].\n\n[img]x.png[/img] End &amp; done.";
        assert_eq!(strip_display_markup(text), "Bold and a link.\n\nEnd & done.");
    }

    #[test]
    fn a_loaded_game_spells_its_own_acronyms()
    {
        let root = crate::test_support::test_fixture_root("declared-acronyms");
        let game = crate::test_support::StubGame {
            id: "crate-game",
            operations: &["propose_operations"],
            needle: "",
            accepted: "{}",
            refused: "{}",
            capabilities: &[("game", "[game]\nacronyms = [\"CrG\", \"Crate II\"]\n")],
        };
        game.write(&root);
        assert_eq!(humanize_mod_name("crg_doors-crateii"), "Crg Doors Crateii");
        let _loaded = crate::test_support::AddedPackages::load(&root);
        assert_eq!(humanize_mod_name("crg_doors-crateii"), "CrG Doors Crate II");
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn repairs_utf8_text_read_as_latin1()
    {
        let original = "Ни для кого";
        let mojibake: String = original
            .as_bytes()
            .iter()
            .map(|byte| *byte as char)
            .collect();
        assert_eq!(repair_mojibake(&mojibake), original);
        // Legitimate Latin-1 text is not valid UTF-8 when narrowed and stays put.
        assert_eq!(repair_mojibake("café"), "café");
    }

    #[test]
    fn repairs_utf8_text_read_as_windows_1252()
    {
        // `It’s fast — really…` read as Windows-1252: each of the quote, the
        // dash and the ellipsis became `â`, `€` and one more character.
        let mojibake = "It\u{e2}\u{20ac}\u{2122}s fast \u{e2}\u{20ac}\u{201d} really\u{e2}\u{20ac}\u{a6}";
        assert_eq!(repair_mojibake(mojibake), "It\u{2019}s fast \u{2014} really\u{2026}");
        let legitimate = "5 \u{20ac} for the Brand\u{2122} caf\u{e9}";
        assert_eq!(repair_mojibake(legitimate), legitimate);
    }

    #[test]
    fn summarizes_on_a_sentence_boundary()
    {
        let text = "A short first sentence. A second sentence that would not fit.";
        assert_eq!(summarize_text(text, SAMPLE_MAX_CHARS), "A short first sentence.");
    }
}
