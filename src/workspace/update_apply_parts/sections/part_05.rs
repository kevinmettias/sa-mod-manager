
    fn write_zip(path: &Path, name: &str, body: &[u8])
    {
        let file = fs::File::create(path).expect("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(name, options).expect("start zip entry");
        use std::io::Write;
        zip.write_all(body).expect("write zip entry");
        zip.finish().expect("finish zip");
    }
