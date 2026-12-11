
    fn make_set(root: &Path, live: &Path)
    {
        let roots = [SaveRootSource {
            label: "saves",
            path: live,
        }];
        create_save_set(root, "main", None, NewSaveSetSource::Live(&roots)).fixture("create set");
    }
