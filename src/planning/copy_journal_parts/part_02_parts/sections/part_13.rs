
    #[test]
    fn file_hash_streams_large_files_without_changing_the_result()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-hash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        let path = root.join("big.img");
        // Larger than HASH_BUFFER_BYTES so hashing spans several read chunks.
        let payload_bytes: Vec<u8> = (0..(HASH_BUFFER_BYTES * SAMPLE_CHUNKS + SAMPLE_TAIL_BYTES))
            .map(|index| (index % SAMPLE_BYTE_MODULUS) as u8)
            .collect();
        fs::write(&path, &payload_bytes).expect("the test fixture is created before this assertion reads it");

        assert_eq!(file_hash(&path).expect("the test fixture is created before this assertion reads it"), reference_fowler_noll_vo_hash(&payload_bytes));

        // An empty file hashes to the FNV offset basis, unchanged by streaming.
        let empty = root.join("empty.bin");
        fs::write(&empty, b"").expect("the test fixture is created before this assertion reads it");
        assert_eq!(file_hash(&empty).expect("the test fixture is created before this assertion reads it"), reference_fowler_noll_vo_hash(b""));

        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
