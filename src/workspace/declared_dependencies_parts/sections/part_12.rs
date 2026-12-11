
    fn status_of<'a>(requirements: &'a [DeclaredRequirement], dependency: &str) -> &'a str
    {
        return &requirements
            .iter()
            .find(|requirement| requirement.dependency == dependency)
            .expect("requirement is listed")
            .status;
    }
