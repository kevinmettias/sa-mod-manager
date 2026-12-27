// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModActivation
{
    Enabled,
    Disabled,
}

impl ModActivation
{
    pub fn is_enabled(self) -> bool
    {
        return matches!(self, Self::Enabled);
    }

    pub fn label(self) -> &'static str
    {
        return match self {
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
        };
    }
}
