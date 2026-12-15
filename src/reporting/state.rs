// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// A UTF-8 byte-order mark opens a text control file.
#[cfg(test)]
const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// The manager's state folder inside every game folder it manages.
const STATE_FOLDER_NAME: &str = ".sa-mod-manager";

pub(crate) fn state_directory(game_root: &Path) -> PathBuf
{
    return game_root.join(STATE_FOLDER_NAME);
}

/// A path recorded into a game's state folder, as the same place in
/// `state_root`: the state folder of the record that names it. Records hold
/// absolute paths into the state folder as it was when they were written; once
/// the game folder moves (or is copied) they name the old place, gone or
/// another copy's state. The same place under the record's own state folder is
/// the one meant whenever it exists. Any other path is returned unchanged.
pub(crate) fn rehome_state_path(recorded: &Path, state_root: &Path) -> PathBuf
{
    let Some((recorded_state, inside)) = split_at_state_folder(recorded) else {
        return recorded.to_path_buf();
    };
    let folder_key = |path: &Path| {
        return path
            .to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_lowercase();
    };
    if folder_key(&recorded_state) == folder_key(state_root)
    {
        return recorded.to_path_buf();
    }
    let rehomed = state_root.join(inside);
    return if rehomed.exists() { rehomed } else { recorded.to_path_buf() };
}

/// The same place as `recorded`, a path inside some state folder, inside
/// `state_root`, whether or not anything is there yet; `None` for a path in no
/// state folder. A record kept in a state folder (a trash batch) means its own
/// state folder, wherever the game folder has moved since it was written.
pub(crate) fn same_place_in_state(recorded: &Path, state_root: &Path) -> Option<PathBuf>
{
    let (_, inside) = split_at_state_folder(recorded)?;
    return Some(state_root.join(inside));
}

/// Where `recorded` lies inside its state folder (`mods/a/mod.json`), the same
/// wherever the game folder is; `None` for a path in no state folder.
pub(crate) fn path_in_state_folder(recorded: &Path) -> Option<PathBuf>
{
    return split_at_state_folder(recorded).map(|(_, inside)| inside);
}

/// The game folder whose state folder holds `recorded`, a path recorded inside
/// one; `None` for a path in no state folder.
pub(crate) fn game_root_of_state_path(recorded: &Path) -> Option<PathBuf>
{
    let (recorded_state, _) = split_at_state_folder(recorded)?;
    return recorded_state.parent().map(Path::to_path_buf);
}

/// Whether `path` lies in the manager's own state folder under `game_root`,
/// spelled in any case. Nothing a mod provides is ever written there: it holds
/// the profiles, journals and backups a run and its cleanup depend on.
pub(crate) fn is_in_state_directory(path: &Path, game_root: &Path) -> bool
{
    let Ok(relative) = path.strip_prefix(game_root) else {
        return false;
    };
    let state = state_directory(game_root);
    let Some(name) = state.file_name() else {
        return false;
    };
    return relative
        .components()
        .next()
        .is_some_and(|component| component.as_os_str().eq_ignore_ascii_case(name));
}

/// Generous upper bound for a single manager-written control file (a profile,
/// mod, or import manifest — all small JSON). Anything larger is corrupt or
/// hostile and is refused before it is parsed.
pub(crate) const MAX_CONTROL_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// Refuse to replace a lenient JSON store this build cannot read. Such a
/// store reads as empty when it cannot be parsed, so a damaged file never
/// breaks loading; but a caller that read it, changed one entry and writes the
/// whole store back holds none of what the file kept, and writing would
/// silently drop all of it. A missing file is fine to create.
pub(crate) fn ensure_store_replaceable<Stored: serde::de::DeserializeOwned>(
    path: &Path,
    max_bytes: u64,
    what: &str,
) -> Result<(), AppError>
{
    if !path.exists()
    {
        return Ok(());
    }
    let text = read_capped(path, max_bytes)?;
    if let Err(err) = serde_json::from_str::<Stored>(&text)
    {
        return Err(AppError::Usage(format!(
            "{what} {} cannot be read ({err}); fix it or move it aside so saving \
             does not overwrite what it holds",
            path.display()
        )));
    }
    return Ok(());
}

/// Read a control file (journal, manifest, config) into a string, refusing any
/// input larger than `max_bytes`. Manager-written control files are small; a
/// file bigger than the cap is corrupt or hostile, and reading it whole would
/// let it dictate our memory use. Reads one byte past the cap so a file exactly
/// at the limit still succeeds while an over-limit one fails deterministically.
pub(crate) fn read_capped(path: &Path, max_bytes: u64) -> Result<String, AppError>
{
    use std::io::Read;
    let file = fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .with_context(|| format!("read {}", path.display()))?;
    if bytes.len() as u64 > max_bytes
    {
        return Err(AppError::Usage(format!(
            "{} is larger than the {max_bytes}-byte limit for a manager control file; refusing to read it",
            path.display()
        )));
    }
    let text = String::from_utf8(bytes).map_err(|err| {
        AppError::Usage(format!("{} is not valid UTF-8", path.display()))
            .context(format!("decode capped file as UTF-8: {err}"))
    })?;
    // Windows PowerShell's `Set-Content -Encoding UTF8` (and some editors)
    // prepend EF BB BF. `serde_json` rejects the BOM as "expected value at line
    // 1 column 1", so strip it here for every control-file reader at once.
    return Ok(strip_utf8_bom(text));
}

/// Remove a leading UTF-8 byte-order mark, if present. A BOM is metadata, not
/// content; JSON, INI and journal consumers all expect the first character to
/// be meaningful.
pub(crate) fn strip_utf8_bom(text: String) -> String
{
    return text.strip_prefix('\u{feff}').unwrap_or(&text).to_string();
}

pub(crate) fn package_id(path: &Path) -> String
{
    let stem = path
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("package");
    return safe_name(stem);
}

/// Normalize a user-supplied profile name and, when the safe form differs from
/// what was typed, return a note so the silent rename is surfaced to the user
/// instead of quietly mapping (e.g.) `My Profile!` to `my_profile`.
pub(crate) struct SafeProfileName
{
    pub(crate) name: String,
    pub(crate) note: Option<String>,
}

pub(crate) fn safe_profile_name(input: &str) -> SafeProfileName
{
    let trimmed = input.trim();
    let safe = safe_name(trimmed);
    let note = if safe == trimmed {
        None
    } else {
        Some(format!(
            "profile name `{trimmed}` was normalized to `{safe}`"
        ))
    };
    return SafeProfileName { name: safe, note };
}

/// The id a profile or mod name stands for: ASCII letters and digits, with
/// other characters folded into `_`. Cyrillic is read in Latin letters first
/// (`Машина` is `mashina`); a name with no reading in ASCII (Chinese, Greek…)
/// keeps an id of its own, stable for the name, instead of the `unnamed` every
/// such name shared.
pub(crate) fn safe_name(value: &str) -> String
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
    let digest = sa_mod_manager_content_identity::sha256_bytes(name.as_bytes());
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
pub(crate) fn ascii_only_safe_name(value: &str) -> String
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
/// alphanumeric runs. Named so the branch reads as its meaning rather than as
/// a three-way operator chain.
fn is_safe_name_separator(ch: char) -> bool
{
    return ch == '-' || ch == '_' || ch == '.';
}

/// A path recorded inside a state folder, split into that folder and the path
/// below it; `None` for a path in no state folder.
fn split_at_state_folder(recorded: &Path) -> Option<(PathBuf, PathBuf)>
{
    let components: Vec<std::path::Component<'_>> = recorded.components().collect();
    let marker = components
        .iter()
        .rposition(|component| component.as_os_str().eq_ignore_ascii_case(STATE_FOLDER_NAME))?;
    let inside_start = marker.checked_add(1)?;
    let (state_components, inside_components) = components.split_at_checked(inside_start)?;
    let recorded_state: PathBuf = state_components.iter().collect();
    let inside: PathBuf = inside_components.iter().collect();
    return Some((recorded_state, inside));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the control file under judgment is what these name.
    const SMALL_CAP: u64 = 5;
    const READ_CAP: u64 = 64;

    #[test]
    fn a_name_in_another_script_keeps_an_id_of_its_own()
    {
        // Ids keep ASCII letters and digits only, so every name written in
        // Cyrillic (or Chinese, Greek…) became `unnamed`: a second Russian
        // profile could not be created ("profile already exists: unnamed"),
        // and a second Russian-named archive could not be imported without
        // a hand-picked --as-id. A Cyrillic name now reads as itself in Latin
        // letters; a script with no reading keeps a stable id of its own.
        assert_eq!(safe_name("Машина"), "mashina");
        assert_eq!(safe_name("Самолёт"), "samolyot");
        assert_eq!(safe_name("Мой профиль"), "moy_profil");
        assert_ne!(safe_name("Машина v2"), safe_name("Самолёт v2"));
        assert!(safe_name("改装车").starts_with("unnamed_"), "{}", safe_name("改装车"));
        assert_ne!(safe_name("改装车"), safe_name("赛车"));
        assert_eq!(safe_name("改装车"), safe_name("改装车"), "the id is stable");
        for name in ["Машина v2", "改装车", "Мой профиль"]
        {
            let id = safe_name(name);
            assert_eq!(safe_name(&id), id, "{name}: an id stays itself");
        }
        // Names already in ASCII, accented Latin and punctuation-only names
        // keep the ids they always had.
        assert_eq!(safe_name("My Profile!"), "my_profile");
        assert_eq!(safe_name("Café Racer"), "caf_racer");
        assert_eq!(safe_name("!!!"), "unnamed");
    }

    #[test]
    fn a_recorded_state_path_follows_the_state_folder_of_its_record()
    {
        // A moved game's records name the old state folder (gone); a copied
        // game's name the original's (still there). Either way the same place
        // under the record's own state folder is the one meant.
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-rehome-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let original = base.join("original").join(".sa-mod-manager");
        let copy = base.join("copy").join(".sa-mod-manager");
        let source = |state: &Path| state.join("library").join("m").join("source");
        fs::create_dir_all(source(&original)).expect("the original's library");
        fs::create_dir_all(source(&copy)).expect("the copy's library");

        assert_eq!(rehome_state_path(&source(&original), &copy), source(&copy), "a copy reads its own library");
        assert_eq!(rehome_state_path(&source(&copy), &copy), source(&copy), "its own path is kept");
        let moved_away = base
            .join("moved away")
            .join(".sa-mod-manager")
            .join("library")
            .join("m")
            .join("source");
        assert_eq!(rehome_state_path(&moved_away, &copy), source(&copy), "a moved game reads where it is now");
        let unmatched = original.join("library").join("other").join("source");
        assert_eq!(rehome_state_path(&unmatched, &copy), unmatched, "nothing to follow to: kept as recorded");
        let outside = base.join("dev").join("mod");
        assert_eq!(rehome_state_path(&outside, &copy), outside, "a path outside any state folder is kept");
        fs::remove_dir_all(&base).expect("remove the fixture");
    }

    const CONTROL_FILE_LIMIT: u64 = 5;
    #[test]
    fn read_capped_accepts_up_to_the_limit_and_refuses_beyond_it()
    {
        let dir = env::temp_dir().join(format!(
            "sa-mod-manager-readcap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&dir)
            .expect("the test fixture is created before this assertion reads it");
        let path = dir.join("control.txt");

        // A file exactly at the limit is read in full.
        fs::write(&path, b"12345")
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            read_capped(&path, CONTROL_FILE_LIMIT)
                .expect("the test fixture is created before this assertion reads it"),
            "12345"
        );

        // One byte over the limit is refused rather than slurped.
        fs::write(&path, b"123456")
            .expect("the test fixture is created before this assertion reads it");
        let err = read_capped(&path, SMALL_CAP).unwrap_err().to_string();
        assert!(err.contains("limit"), "{err}");

        fs::remove_dir_all(&dir)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn read_capped_strips_utf8_bom()
    {
        let dir = env::temp_dir().join(format!(
            "sa-mod-manager-readbom-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&dir)
            .expect("the test fixture is created before this assertion reads it");
        let path = dir.join("profile.json");
        // UTF-8 BOM followed by a minimal JSON object, as PowerShell writes it.
        let mut content = UTF8_BOM.to_vec();
        content.extend_from_slice(b"{}");
        fs::write(&path, content)
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            read_capped(&path, READ_CAP).expect("the test fixture is created before this assertion reads it"),
            "{}"
        );
        fs::remove_dir_all(&dir)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn safe_profile_name_warns_only_when_it_rewrites()
    {
        // Already-safe names produce no note.
        let result = safe_profile_name("vanilla-plus");
        let name = result.name;
        let note = result.note;
        assert_eq!(name, "vanilla-plus");
        assert!(note.is_none());

        // A name needing normalization returns the safe form and a note that
        // mentions both the original and rewritten values.
        let result = safe_profile_name("My Profile!");
        let name = result.name;
        let note = result.note;
        assert_eq!(name, "my_profile");
        let note = note.expect("expected a normalization note");
        assert!(note.contains("My Profile!"), "{note}");
        assert!(note.contains("my_profile"), "{note}");
    }
}
