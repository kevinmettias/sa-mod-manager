/// A rule that emits a compatibility hint when a package path contains any
/// alias. Owned string_list so hints can be extended from a user config file.
pub struct ContextRule
{
    pub aliases: Vec<String>,
    pub hint: String,
}
