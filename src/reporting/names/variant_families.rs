//! Variant-family keys that group sibling choice folders (resolution, install mode, architecture, quality, level) and the family root of a candidate.


/// Adjacent-token checks compare pairs.
pub(super) const PAIR_WINDOW: usize = 2;

/// Whether the words of a folder name hold an entry a game's package declares
/// for one way to play or to install a mod. An entry is one word or two in a row.
fn has_declared_words(tokens: &[&str], declared: &[String]) -> bool
{
    return declared.iter().any(|entry| {
        let words: Vec<&str> = entry.split(' ').collect();
        return tokens.windows(words.len()).any(|run| return run == words.as_slice());
    });
}

/// Name key shared by sibling variant folders. `None` when the folder
/// carries no variant marker, so ordinary folders are never a choice.
/// `install_mode_words` are the game's own words for a way to play or install.
pub(crate) fn variant_family_key(folder: &str, install_mode_words: &[String]) -> Option<String>
{
    let lower = folder.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty()
    {
        return None;
    }
    let is_resolution = |token: &str| {
        let digits = token.strip_suffix('p').unwrap_or("");
        (!digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit()))
            || matches!(token, "2k" | "4k" | "8k" | "hd" | "sd")
    };
    if tokens.iter().any(|token| is_resolution(token))
    {
        let remaining: Vec<&str> = tokens
            .iter()
            .copied()
            .filter(|token| !is_resolution(token))
            .collect();
        let generic = remaining
            .iter()
            .all(|token| matches!(*token, "version" | "res" | "resolution" | "quality" | "texture" | "textures" | "pack" | "mode"));
        return Some(if remaining.is_empty() {
            "resolution".to_string()
        } else if generic {
            // "HD Version" beside "Low res version" is one quality choice, not
            // two unrelated families.
            "kind:quality".to_string()
        } else {
            remaining.join(" ")
        });
    }
    // Distribution modes are one choice per package: additive vs replacement
    // content, and single-player vs multiplayer-server content. Siblings are
    // grouped whatever the folder spelling (`[Add-On]`, `Replace`, `SP`,
    // `Multiplayer`, or the name of a game's multiplayer client).
    let is_install_mode = has_declared_words(&tokens, install_mode_words) || tokens.windows(PAIR_WINDOW).any(|pair| {
        pair == ["add", "on"]
            || pair == ["single", "player"]
            || pair == ["multi", "player"]
    }) || tokens.iter().any(|token| {
        matches!(
            *token,
            "addon"
                | "replace"
                | "replacement"
                | "sp"
                | "mp"
                | "singleplayer"
                | "multiplayer"
                // Loader delivery for DirectX hooking mods (ENB, ReShade,
                // dgVoodoo): a wrapper DLL and an injector are one choice.
                | "wrapper"
                | "injector"
                // Delivery method stated as a folder: a loose manual install
                // beside the tool's own installer package.
                | "manual"
                | "install"
                | "installer"
        )
    });
    if is_install_mode
    {
        return Some("kind:install-mode".to_string());
    }
    // Architecture folders: install the build for the game's bitness, not both.
    let is_architecture = tokens.iter().any(|token| {
        matches!(*token, "x64" | "x86" | "x32" | "win64" | "win32" | "amd64")
    }) || tokens
        .windows(PAIR_WINDOW)
        .any(|pair| pair == ["64", "bit"] || pair == ["32", "bit"]);
    if is_architecture
    {
        return Some("kind:architecture".to_string());
    }
    // Quality tiers ship the same content at different settings ("1 - High",
    // "2 - Medium", "Low", "Ultra"); install one, not all.
    if tokens
        .iter()
        .any(|token| matches!(*token, "high" | "medium" | "low" | "ultra" | "quality"))
    {
        return Some("kind:quality".to_string());
    }
    // Degree and quantity levels: "For Less Mods" / "For More Mods",
    // "Default Trash Density" / "More Trash Density", "0,5x traffic" /
    // "5x traffic". Siblings each name one setting level; installing all of
    // them would overwrite one complete choice with another.
    if tokens.iter().any(|token| {
        matches!(
            *token,
            "less"
                | "more"
                | "fewer"
                | "default"
                | "standard"
                | "stock"
                | "vanilla"
                | "custom"
                | "remove"
                | "none"
                | "disabled"
                | "enabled"
        ) || is_multiplier_token(token)
    })
    {
        return Some("kind:level".to_string());
    }
    for marker in ["version", "edition", "variant", "preset", "alternative"]
    {
        if tokens
            .iter()
            .any(|token| *token == marker || token.ends_with(marker))
        {
            return Some(format!("kind:{marker}"));
        }
    }
    return None;
}

/// A quantity multiplier folder token: `2x`, `0,5x`, `1.5x` (the tokenizer
/// splits punctuation, so the numeric part is what remains before the `x`).
pub(super) fn is_multiplier_token(token: &str) -> bool
{
    let Some(digits) = token.strip_suffix('x') else {
        return false;
    };
    return !digits.is_empty()
        && digits.chars().all(|character| character.is_ascii_digit());
}

/// The variant-family folder a candidate belongs to, when one of its ancestors
/// is a marked choice (`1 - High`, `Minimal Edition`, …). Shared-file
/// alternative detection then groups whole choices instead of every file
/// candidate inside them, which otherwise turns one tier folder into dozens of
/// per-file option roots.
pub(crate) fn option_family_root(source: &str, install_mode_words: &[String]) -> String
{
    let parts: Vec<&str> = source.split('/').filter(|part| !part.is_empty()).collect();
    let marked = parts
        .iter()
        .rposition(|part| return variant_family_key(part, install_mode_words).is_some());
    if let Some(family) = marked.and_then(|index| parts.get(..=index))
    {
        return family.join("/");
    }
    return source.to_string();
}
