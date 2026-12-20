//! Stable ASCII ids for profiles, mods and packages, with transliteration for
//! Cyrillic and a content-derived fallback for scripts without a Latin reading.

/// The id a profile or mod name stands for: ASCII letters and digits, with
/// other characters folded into `_`. Cyrillic is read in Latin letters first
/// (`Машина` is `mashina`); a name with no reading in ASCII (Chinese, Greek…)
/// keeps an id of its own, stable for the name, instead of the `unnamed` every
/// such name shared.
pub fn safe_name(value: &str) -> String
{
    let readable = transliterate_cyrillic(value);
    let id = ascii_safe_name(&readable);
    if id.is_empty()
    {
        return unreadable_name_id(value);
    }
    return id;
}

/// Cyrillic letters (Russian, Ukrainian, Belarusian) as they read in Latin
/// letters; everything else as it is.
fn transliterate_cyrillic(value: &str) -> String
{
    let mut out = String::with_capacity(value.len());
    for ch in value.chars()
    {
        let lower = ch.to_lowercase().next().unwrap_or(ch);
        match CYRILLIC_LATIN.iter().find(|(letter, _latin)| *letter == lower)
        {
            Some((_letter, latin)) => out.push_str(latin),
            None => out.push(ch),
        }
    }
    return out;
}

/// How each lowercase Cyrillic letter reads in Latin letters.
const CYRILLIC_LATIN: [(char, &str); 38] = [
    ('а', "a"), ('б', "b"), ('в', "v"), ('г', "g"), ('д', "d"), ('е', "e"), ('ё', "yo"), ('ж', "zh"),
    ('з', "z"), ('и', "i"), ('й', "y"), ('к', "k"), ('л', "l"), ('м', "m"), ('н', "n"), ('о', "o"),
    ('п', "p"), ('р', "r"), ('с', "s"), ('т', "t"), ('у', "u"), ('ф', "f"), ('х', "kh"), ('ц', "ts"),
    ('ч', "ch"), ('ш', "sh"), ('щ', "shch"), ('ъ', ""), ('ы', "y"), ('ь', ""), ('э', "e"), ('ю', "yu"),
    ('я', "ya"), ('є', "ye"), ('і', "i"), ('ї', "yi"), ('ґ', "g"), ('ў', "u"),
];

/// The id of a name with nothing readable in ASCII. Punctuation alone is
/// `unnamed`, as always; the letters of a script without a Latin reading
/// give an id of their own, the same every time the name is given.
fn unreadable_name_id(value: &str) -> String
{
    let name = value.trim().to_lowercase();
    if !name.chars().any(char::is_alphanumeric)
    {
        return UNNAMED.to_string();
    }
    let digest = crate::sha256_bytes(name.as_bytes());
    let hex = digest.trim_start_matches("sha256:");
    let short = hex.get(..UNREADABLE_ID_HEX_CHARS).unwrap_or(hex);
    return format!("{UNNAMED}_{short}");
}

/// The id of a name that has none of its own.
const UNNAMED: &str = "unnamed";
/// How much of the name's digest tells two unreadable names apart.
const UNREADABLE_ID_HEX_CHARS: usize = 8;

/// The id `value` had before names in other scripts were read: Cyrillic
/// dropped like any other non-ASCII letter, and every fully non-ASCII name
/// `unnamed`. Mods imported then keep these ids.
pub fn ascii_only_safe_name(value: &str) -> String
{
    let id = ascii_safe_name(value);
    if id.is_empty()
    {
        return UNNAMED.to_string();
    }
    return id;
}

/// `value` reduced to ASCII letters, digits and separators, lowercased, with
/// runs of other characters folded into one `_`; empty when nothing is left.
fn ascii_safe_name(value: &str) -> String
{
    let mut out = String::new();
    let mut last_sep = false;
    for ch in value.chars()
    {
        let mapped = if ch.is_ascii_alphanumeric() {
            ch.to_ascii_lowercase()
        } else if is_safe_name_separator(ch) {
            ch
        } else {
            '_'
        };
        if mapped == '_' || mapped == '-'
        {
            if last_sep
            {
                continue;
            }
            last_sep = true;
        }
        else
        {
            last_sep = false;
        }
        out.push(mapped);
    }
    return out.trim_matches(['_', '-', '.']).to_string();
}

/// Characters a normalized profile/mod name keeps unchanged between
/// alphanumeric runs.
fn is_safe_name_separator(ch: char) -> bool
{
    return ch == '-' || ch == '_' || ch == '.';
}
