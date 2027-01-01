//! Contract versions, and which of them the host still understands.

use std::fmt;

/// What a plugin module is written against.
///
/// 1.1 added `read_unpacked_range`, 1.2 `read_lz4_range`, 1.3 `read_deflate_range`, and 1.4
/// the surveys of `world` with `read_survey`, and a scale and simple versions to its things.
pub const MODULE_CONTRACT: ContractVersion = ContractVersion::release(1, 4);

/// What a package's data files are written against.
///
/// 1.1 added `run_in_window` to the `[game]` table of `game.toml`, 1.2 `drawings` to
/// the `[icons]` of `world-map.toml`, 1.3 the files `memory.toml` and `byte-tools.toml`,
/// 1.4 `satellite` to the `[image]` of `world-map.toml`, 1.5 `taken_back` to the
/// `[[available]]` of `story.toml`, 1.6 `sum`, `any_of` and `at_most` to a state of
/// `progress.toml`, 1.7 `listed_under` and `named` to the `[[places]]` of
/// `world-map.toml`, 1.8 places there without `items` or `position`, with `symbol`
/// and `only_with`, and 1.9 `[[wording]]` to `progress.toml` and `story.toml` and
/// `only_for` to the `[[available]]` of the latter, and `percent` to `save-editor.toml`,
/// 1.10 `[[live.list]]` and `[[live.number]]` to `world-map.toml`, 1.11
/// `no_positions` to a `[[layer]]` of `world-map.toml`, and 1.12 `by_hand`
/// to a state of `progress.toml`.
pub const PACKAGE_CONTRACT: ContractVersion = ContractVersion::release(1, 12);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage
{
    Draft,
    Release,
}

/// `MAJOR.MINOR`, or `MAJOR.MINOR-draft` for what came before that release.
///
/// A new minor version only adds: operations, optional fields, file calls. A
/// new major version changes the meaning of something that was there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContractVersion
{
    major: u32,
    minor: u32,
    stage: Stage,
}

impl ContractVersion
{
    const fn release(major: u32, minor: u32) -> Self
    {
        return Self { major, minor, stage: Stage::Release };
    }

    /// Read `MAJOR.MINOR` or `MAJOR.MINOR-draft`.
    ///
    /// # Errors
    ///
    /// When the text is neither.
    pub fn parse(text: &str) -> Result<Self, String>
    {
        let Some((major, rest)) = text.split_once('.') else
        {
            return Err(format!("`{text}` is not MAJOR.MINOR"));
        };
        let (minor, stage) = match rest.strip_suffix("-draft")
        {
            Some(minor) => (minor, Stage::Draft),
            None => (rest, Stage::Release),
        };
        return Ok(Self { major: number("major", major)?, minor: number("minor", minor)?, stage });
    }

    /// Whether a host that implements this version understands what was written
    /// against `other`: the same major version, and nothing newer.
    #[must_use]
    pub fn accepts(self, other: Self) -> bool
    {
        return self.major == other.major && other <= self;
    }

    /// Whether a host that implements this version can read data written against
    /// `other`: the same major version. What a later minor version added is
    /// optional, so the host leaves it out.
    #[must_use]
    pub fn reads(self, other: Self) -> bool
    {
        return self.major == other.major;
    }

    /// As [`Self::accepts`] for the version a package states, with the reason
    /// it is refused.
    ///
    /// # Errors
    ///
    /// When the text is no version, or one this version does not accept.
    pub fn check(self, stated: &str) -> Result<(), String>
    {
        let other = Self::parse(stated).map_err(|reason| return format!("contract {reason}"))?;
        if self.accepts(other)
        {
            return Ok(());
        }
        return Err(format!("contract `{stated}` is not supported (host contract is `{self}`)"));
    }
}

fn number(label: &str, text: &str) -> Result<u32, String>
{
    if text.is_empty() || !text.chars().all(|character| return character.is_ascii_digit())
    {
        return Err(format!("{label} `{text}` is not a number"));
    }
    return text.parse().map_err(|reason| return format!("{label} `{text}`: {reason}"));
}

impl fmt::Display for ContractVersion
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        write!(formatter, "{}.{}", self.major, self.minor)?;
        return match self.stage
        {
            Stage::Draft => formatter.write_str("-draft"),
            Stage::Release => Ok(()),
        };
    }
}
