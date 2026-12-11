
    impl ProfileRowState
    {
        fn is_enabled(self) -> bool
        {
            return matches!(self, ProfileRowState::Enabled);
        }
    }
