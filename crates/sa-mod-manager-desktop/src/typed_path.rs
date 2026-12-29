//! Paths as they are typed or pasted.

/// A path without the quotes around it: the Explorer copies one with them.
pub(crate) fn typed_path(text: &str) -> &str
{
    return text.trim().trim_matches('"').trim();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_path_copied_in_the_explorer_loses_its_quotes()
    {
        assert_eq!(typed_path(" \"D:\\My games\\SGTA400\" "), "D:\\My games\\SGTA400");
        assert_eq!([typed_path("D:\\a b"), typed_path("\"\""), typed_path("  ")], ["D:\\a b", "", ""]);
    }
}
