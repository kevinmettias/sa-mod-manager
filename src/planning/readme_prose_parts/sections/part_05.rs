
    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).fixture("create fixture zip");
        let mut zip = zip::ZipWriter::new(file);
        for (name, text) in entries
        {
            zip.start_file(*name, SimpleFileOptions::default())
                .fixture("start zip entry");
            zip.write_all(text.as_bytes()).fixture("write zip entry");
        }
        zip.finish().fixture("finish zip");
    }
