//! Every name of a template once, so that names are compared as numbers while it runs.

use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Name(u32);

#[derive(Debug, Default)]
pub(crate) struct Names
{
    known: HashMap<Arc<str>, Name>,
    texts: Vec<Arc<str>>,
}

impl Names
{
    pub fn of(&mut self, text: &str) -> Name
    {
        if let Some(name) = self.known.get(text)
        {
            return *name;
        }
        let name = Name(u32::try_from(self.texts.len()).unwrap_or(u32::MAX));
        let text: Arc<str> = Arc::from(text);
        self.texts.push(Arc::clone(&text));
        self.known.insert(text, name);
        return name;
    }

    /// The name, when the template says it anywhere.
    pub fn find(&self, text: &str) -> Option<Name>
    {
        return self.known.get(text).copied();
    }

    pub fn text(&self, name: Name) -> &str
    {
        return usize::try_from(name.0).ok().and_then(|index| return self.texts.get(index)).map_or("", |text| return text);
    }

    pub fn all(&self) -> impl Iterator<Item = (Name, &str)>
    {
        return self.known.iter().map(|(text, name)| return (*name, &**text));
    }
}
