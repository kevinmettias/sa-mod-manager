//! Which story a save belongs to, where one game has several: the game itself and
//! each of its episodes. They share a folder and the names of their files.

use crate::prelude::*;
use crate::save_layout::AnnotatedLayout;
use crate::world_map::parse_color;
use super::applies::AppliesWhen;
use super::schema::ProgressLayout;

/// One story of a game that has several.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Campaign
{
    /// Its place among the stories of the package.
    pub order: usize,
    pub name: String,
    pub color: [u8; 3],
}

/// `[[campaign]]`: the saves of one story.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CampaignSchema
{
    name: String,
    /// `#rrggbb`: what its saves are marked with.
    color: String,
    when: AppliesWhen,
}

/// The stories of a package, each with the saves that belong to it.
#[derive(Clone, Debug, Default)]
pub(super) struct Campaigns
{
    stories: Vec<(Campaign, AppliesWhen)>,
}

impl Campaigns
{
    pub(super) fn parse(schemas: Vec<CampaignSchema>) -> Result<Self, AppError>
    {
        let wrong = |name: &str, reason: &str| return AppError::Usage(format!("progress.toml campaign `{name}` {reason}"));
        let mut names = BTreeSet::new();
        let mut stories = Vec::with_capacity(schemas.len());
        for (order, schema) in schemas.into_iter().enumerate()
        {
            if schema.name.trim().is_empty() || !names.insert(schema.name.clone())
            {
                return Err(wrong(&schema.name, "needs a name of its own"));
            }
            let color = parse_color(&schema.color).ok_or_else(|| return wrong(&schema.name, "needs a color like `#d98c3b`"))?;
            stories.push((Campaign { order, name: schema.name, color }, schema.when));
        }
        return Ok(Self { stories });
    }

    fn of(&self, annotated: &AnnotatedLayout) -> Option<Campaign>
    {
        return self.stories.iter().find(|(_, when)| return when.holds(annotated)).map(|(campaign, _)| return campaign.clone());
    }
}

impl ProgressLayout
{
    /// The story that a save belongs to, where the package tells several apart.
    pub(super) fn campaign_of(&self, annotated: &AnnotatedLayout) -> Option<Campaign>
    {
        return self.campaigns.of(annotated);
    }
}
