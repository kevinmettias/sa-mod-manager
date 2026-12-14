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

    #[test]
    fn a_russian_readme_saved_in_windows_1251_reads_as_russian()
    {
        // Russian modders save readmes from Notepad in Windows-1251. Every
        // legacy readme was read as Windows-1252, so `Установка` reached the
        // analysis and the readme view as `Óñòàíîâêà`. A Western readme with
        // an accented letter here and there still reads as Windows-1252.
        let root = test_root("readme_cp1251");
        let package = root.join("package");
        fs::create_dir_all(&package).fixture("create the package folder");
        let russian = "Установка: скопируйте папку «Машина» в modloader.";
        fs::write(package.join("readme.txt"), to_windows_1251(russian)).fixture("write the readme");
        let german = [b"Gr".as_slice(), &[GERMAN_SMALL_O_UMLAUT, GERMAN_SHARP_S], b"e: kopiere den Ordner."].concat();
        fs::write(package.join("liesmich.txt"), &german).fixture("write the German readme");

        let read = read_package_text_file(&package, "readme.txt", SAMPLE_READ_LIMIT).fixture("read the readme");
        assert_eq!(read.as_deref(), Some(russian));
        let read = read_package_text_file(&package, "liesmich.txt", SAMPLE_READ_LIMIT).fixture("read the German readme");
        assert_eq!(read.as_deref(), Some("Größe: kopiere den Ordner."));
        remove_directory_if_exists(&root).fixture("remove the fixture");
    }

    /// `text` in Windows-1251, for the ASCII and Russian letters and the
    /// guillemets the fixture uses.
    fn to_windows_1251(text: &str) -> Vec<u8>
    {
        return text
            .chars()
            .map(|character| match character
            {
                'А'..='я' => u8::try_from(u32::from(character).saturating_sub(u32::from('А')).saturating_add(CP1251_CAPITAL_A)).fixture("a Russian letter"),
                '«' => CP1251_LEFT_GUILLEMET,
                '»' => CP1251_RIGHT_GUILLEMET,
                _ => u8::try_from(character).fixture("an ASCII character"),
            })
            .collect();
    }

    /// Where Windows-1251 puts `А`; the Russian alphabet follows in order.
    const CP1251_CAPITAL_A: u32 = 0xC0;
    const CP1251_LEFT_GUILLEMET: u8 = 0xAB;
    const CP1251_RIGHT_GUILLEMET: u8 = 0xBB;
    /// `ö` and `ß` in Windows-1252.
    const GERMAN_SMALL_O_UMLAUT: u8 = 0xF6;
    const GERMAN_SHARP_S: u8 = 0xDF;

    #[test]
    fn a_zip_name_without_the_utf8_flag_extracts_under_the_name_it_stands_for()
    {
        // Linux's zip and macOS's Archive Utility store UTF-8 names without
        // the UTF-8 flag. The zip reader decodes every unflagged name as
        // CP437, so `Машина/` was listed, extracted and installed as
        // `╨£╨░╤ê╨╕╨╜╨░/`, and a readme naming the folder never matched it.
        let root = test_root("zip_unflagged_names");
        let package = root.join("names.zip");
        let name = "Машина/Инструкция.txt";
        write_zip_with_raw_names(&package, &[(name.as_bytes(), "readme")]);

        let entries = list_archive_entries_native(&package)
            .fixture("list the zip")
            .fixture("the native reader lists it");
        let listed: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert!(listed.contains(&name), "listed as written: {listed:?}");
        let read = read_package_text_file(&package, name, SMALL_TEXT_LIMIT).fixture("read the entry");
        assert_eq!(read.as_deref(), Some("readme"), "the listed name reads the entry");
        let target = root.join("out");
        extract_archive_to_directory(&package, &target).fixture("extract the zip");
        let extracted = fs::read_to_string(target.join("Машина").join("Инструкция.txt"))
            .fixture("the entry extracts under its own name");
        assert_eq!(extracted, "readme");
        remove_directory_if_exists(&root).fixture("remove the fixture");
    }

    /// Write a zip whose entry names are `raw` bytes with the UTF-8 flag clear,
    /// as an archiver that does not mark its encoding writes them: the names
    /// are written as same-length ASCII placeholders, then replaced in place.
    fn write_zip_with_raw_names(path: &Path, entries: &[(&[u8], &str)])
    {
        let placeholders: Vec<String> = entries
            .iter()
            .enumerate()
            .map(|(index, (raw, _content))| format!("p{index:02}{}", "x".repeat(raw.len().saturating_sub(PLACEHOLDER_PREFIX_LENGTH))))
            .collect();
        let file = fs::File::create(path).fixture("create the zip");
        let mut zip = zip::ZipWriter::new(file);
        for ((_raw, content), placeholder) in entries.iter().zip(&placeholders)
        {
            zip.start_file(placeholder.as_str(), SimpleFileOptions::default()).fixture("start an entry");
            zip.write_all(content.as_bytes()).fixture("write an entry");
        }
        zip.finish().fixture("finish the zip");
        let mut bytes = fs::read(path).fixture("read the zip");
        for ((raw, _content), placeholder) in entries.iter().zip(&placeholders)
        {
            let needle = placeholder.as_bytes();
            let mut start = 0;
            while let Some(offset) = bytes[start..].windows(needle.len()).position(|window| window == needle)
            {
                let at = start + offset;
                bytes.splice(at..at + needle.len(), raw.iter().copied());
                start = at + raw.len();
            }
        }
        fs::write(path, bytes).fixture("write the renamed zip");
    }

    /// `p00`: the part of a placeholder name that numbers it.
    const PLACEHOLDER_PREFIX_LENGTH: usize = 3;
    /// Enough bytes to read the fixture's short text entries whole.
    const SMALL_TEXT_LIMIT: usize = 64;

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
