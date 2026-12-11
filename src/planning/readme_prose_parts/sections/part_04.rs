
    #[test]
    fn asset_credit_wording_is_recognized()
    {
        assert!(is_provenance_credit_line(
            "model from: forza 4, need for speed rivals"
        ));
        assert!(is_provenance_credit_line("textures are from gta v"));
        assert!(is_provenance_credit_line("converted from gta iv"));
        assert!(!is_provenance_credit_line(
            "you need openiv to install these files"
        ));
        assert!(!is_provenance_credit_line("models are included in this pack"));
    }
