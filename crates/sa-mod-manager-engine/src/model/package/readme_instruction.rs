use crate::prelude::*;

#[derive(Debug)]
pub struct ReadmeInstruction
{
    pub source_readme: String,
    pub line_number: usize,
    pub action: ReadmeAction,
    pub source: Option<String>,
    pub target: Option<String>,
    pub confidence: f32,
    pub text: String,
    pub normalized_text: String,
    pub confidence_reasons: Vec<String>,
}

pub struct ReadmeInsight
{
    pub kind: ReadmeInsightKind,
    pub title: String,
    pub detail: String,
    pub(crate) source_readme: String,
    pub(crate) line_number: usize,
    pub evidence: String,
    pub confidence: f32,
    pub(crate) rule_id: String,
}

pub enum ReadmeInsightKind
{
    Recipe,
    OptionSet,
    Dependency,
    Conflict,
    Layout,
    Rule,
    DryRun,
    Override,
    Language,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadmeAction
{
    Copy,
    /// A copy the author gates on a condition ("if you are having this
    /// problem…"): offered but never installed unless explicitly included.
    ConditionalCopy,
    Requires,
    Optional,
    Conflict,
    LoadAfter,
    LoadBefore,
    DoNotInstall,
}

impl fmt::Display for ReadmeAction
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self {
            ReadmeAction::Copy => write!(f, "copy"),
            ReadmeAction::ConditionalCopy => write!(f, "conditional-copy"),
            ReadmeAction::Requires => write!(f, "requires"),
            ReadmeAction::Optional => write!(f, "optional"),
            ReadmeAction::Conflict => write!(f, "conflict"),
            ReadmeAction::LoadAfter => write!(f, "load-after"),
            ReadmeAction::LoadBefore => write!(f, "load-before"),
            ReadmeAction::DoNotInstall => write!(f, "do-not-install"),
        };
    }
}

impl fmt::Display for ReadmeInsightKind
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self {
            ReadmeInsightKind::Recipe => write!(f, "recipe"),
            ReadmeInsightKind::OptionSet => write!(f, "option-set"),
            ReadmeInsightKind::Dependency => write!(f, "dependency"),
            ReadmeInsightKind::Conflict => write!(f, "conflict"),
            ReadmeInsightKind::Layout => write!(f, "layout"),
            ReadmeInsightKind::Rule => write!(f, "rule"),
            ReadmeInsightKind::DryRun => write!(f, "dry-run"),
            ReadmeInsightKind::Override => write!(f, "override"),
            ReadmeInsightKind::Language => write!(f, "language"),
        };
    }
}
