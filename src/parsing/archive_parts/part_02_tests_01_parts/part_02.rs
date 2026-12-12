    #[test]
    fn missing_7zip_message_explains_native_and_external_backends()
    {
        let message = missing_7zip_error_for_package(Path::new("mod.rar")).to_string();

        assert!(message.contains(".zip and .wrap"));
        assert!(message.contains(".7z and .rar"));
        assert!(message.contains("SA_MOD_MANAGER_7Z"));
    }

    #[test]
    fn parallel_zip_extraction_extracts_every_file_correctly()
    {
        let root = test_root("zip_parallel");
        let package = root.join("many.zip");
        // Enough files across nested dirs to fan out over multiple workers.
        let entries: Vec<(String, String)> = (0..PARALLEL_ZIP_TEST_FILE_COUNT)
            .map(|idx| {
                let name = if idx % PARALLEL_ZIP_TEST_DIRECTORY_MODULUS == 0 {

                    format!("data/file-{idx:02}.txt")
                } else {
                    format!("cleo/nested/file-{idx:02}.txt")
                };
                (name, format!("payload-{idx}"))
            })
            .collect();
        let entry_refs: Vec<(&str, &str)> = entries
            .iter()
            .map(|(name, content)| (name.as_str(), content.as_str()))
            .collect();
        write_zip_package(&package, &entry_refs);

        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("the test fixture is created before this assertion reads it");

        for (name, content) in &entries
        {
            assert_eq!(fs::read_to_string(target.join(name)).fixture("the test fixture is created before this assertion reads it"), *content);
        }
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn encrypted_archive_error_names_the_password_route()
    {
        let error = seven_zip_extract_error(
            Path::new("locked.zip"),
            b"ERROR: The archive is encrypted",
        )
        .to_string();
        assert!(error.contains("password-protected"), "{error}");
        assert!(error.contains("--password-file"), "{error}");
        assert!(error.contains("--password-env"), "{error}");
    }

    #[test]
    fn unsupported_zip_compression_routes_to_seven_zip()
    {
        let root = test_root("zip_method_fallback");
        let package = root.join("deflate64.zip");
        write_zip_with_method(&package, SAMPLE_ZIP_METHOD);
        assert_eq!(archive_backend(&package), ArchiveBackend::SevenZip);
        assert!(
            list_archive_entries_native(&package)
                .fixture("the test fixture is created before this assertion reads it")
                .is_none(),
            "the native listing yields to the 7-Zip backend"
        );
        let normal = root.join("normal.zip");
        write_zip_package(&normal, &[("a.txt", "x")]);
        assert_eq!(archive_backend(&normal), ArchiveBackend::NativeZip);
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

        /// A structurally valid single-entry zip whose compression method is
    /// unusual (9 = Deflate64), the shape the native reader refuses.
    fn write_zip_with_method(path: &Path, method: u16)
    {
        fn push_u16(bytes: &mut Vec<u8>, value: u16)
        {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        fn push_u32(bytes: &mut Vec<u8>, value: u32)
        {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let name = b"a";
        let mut bytes: Vec<u8> = Vec::new();
        push_u32(&mut bytes, ZIP_LOCAL_HEADER_SIGNATURE);
        push_u16(&mut bytes, ZIP_VERSION);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, method);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u16(&mut bytes, name.len() as u16);
        push_u16(&mut bytes, 0);
        bytes.extend_from_slice(name);
        let central_offset = bytes.len() as u32;
        push_u32(&mut bytes, ZIP_CENTRAL_HEADER_SIGNATURE);
        push_u16(&mut bytes, ZIP_VERSION);
        push_u16(&mut bytes, ZIP_VERSION);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, method);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u16(&mut bytes, name.len() as u16);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        push_u32(&mut bytes, 0);
        bytes.extend_from_slice(name);
        let central_size = bytes.len() as u32 - central_offset;
        push_u32(&mut bytes, ZIP_END_SIGNATURE);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 0);
        push_u16(&mut bytes, 1);
        push_u16(&mut bytes, 1);
        push_u32(&mut bytes, central_size);
        push_u32(&mut bytes, central_offset);
        push_u16(&mut bytes, 0);
        fs::write(path, bytes).fixture("the test fixture is created before this assertion reads it");
    }

    fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8>
    {
        let mut bytes = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(io::Cursor::new(&mut bytes));
            for (name, content) in entries
            {
                zip.start_file(*name, SimpleFileOptions::default()).fixture("start entry");
                zip.write_all(content).fixture("write entry");
            }
            zip.finish().fixture("finish zip");
        }
        return bytes;
    }

    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).fixture("the test fixture is created before this assertion reads it");
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, text) in entries
        {
            zip.start_file(*name, options).fixture("the test fixture is created before this assertion reads it");
            zip.write_all(text.as_bytes()).fixture("the test fixture is created before this assertion reads it");
        }
        zip.finish().fixture("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
