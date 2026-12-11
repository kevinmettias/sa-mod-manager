
    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).expect("create fixture zip");
        let mut zip = zip::ZipWriter::new(file);
        for (name, text) in entries
        {
            zip.start_file(*name, SimpleFileOptions::default())
                .expect("start zip entry");
            zip.write_all(text.as_bytes()).expect("write zip entry");
        }
        zip.finish().expect("finish zip");
    }
