
impl SanAndreasModUi
{

    fn resolve_save_roots_for_ui(
        &self,
        profile: &str,
    ) -> Result<UiSaveRoots, AppError>
    {
        let policy = resolve_save_policy(
            &self.game_root(),
            profile,
            &SavePolicyOverrides::default(),
        );
        let root = policy
            .save_root
            .clone()
            .or_else(|| discover_save_root_for_adapter(policy.adapter, None).ok())
            .ok_or_else(|| {
                AppError::Usage(
                    "no save root resolved; configure the profile's save policy or use the CLI"
                        .to_string(),
                )
            })?;
        let adapter = policy.adapter.map(|adapter| adapter.as_str().to_string());
        return Ok((vec![("saves".to_string(), root)], adapter));
    }
}

