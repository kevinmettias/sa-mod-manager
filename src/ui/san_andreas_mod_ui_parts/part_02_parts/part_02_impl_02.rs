
impl SanAndreasModUi
{

    pub(super) fn game_root(&self) -> PathBuf
    {
        let trimmed_root = self.inputs.game_root.trim();
        return PathBuf::from(trimmed_root);
    }
}

