
    fn write_zip(path: &Path, name: &str, body: &[u8])
    {
        let file = fs::File::create(path).fixture("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(name, options).fixture("start zip entry");
        use std::io::Write;
        zip.write_all(body).fixture("write zip entry");
        zip.finish().fixture("finish zip");
    }
