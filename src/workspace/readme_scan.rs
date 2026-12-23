// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// How many readme-like files a heuristic reads per mod.
const MAX_README_FILES: usize = 40;
/// Per-file cap for heuristic scans.
const MAX_README_BYTES: u64 = 128 * 1024;

/// A file worth reading for install/update heuristics: a conventional readme or
/// a small text document. Binary assets are never opened.
pub(crate) fn is_readme_shaped(path: &Path) -> bool
{
    let name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    return name.contains("readme")
        || name.contains("install")
        || name.contains("changelog")
        // extension-vocabulary: allow: generic readme document formats recognized by the host
        || matches!(
            extension.as_str(),
            "txt" | "md" | "html" | "htm" | "nfo" | "rtf"
        );
}

/// Read the mod's readme-like files, bounded in count and size. Each entry is
/// `(file name, decoded text)`; unreadable files are skipped.
pub(crate) fn readme_documents(source_root: &Path) -> Vec<(String, String)>
{
    let Ok(files) = collect_files_recursive(source_root) else {
        return Vec::new();
    };
    let mut documents = Vec::new();
    for file in files
    {
        if documents.len() >= MAX_README_FILES
        {
            break;
        }
        if !is_readme_shaped(&file)
        {
            continue;
        }
        let Ok((text, _encoding)) = read_text_any_encoding_capped(&file, MAX_README_BYTES) else {
            continue;
        };
        let name = file
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("readme")
            .to_string();
        documents.push((name, text));
    }
    return documents;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn reads_only_readme_like_files()
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-readme-scan-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("readme.txt"), "hello").expect("write readme");
        fs::write(root.join("model.dff"), b"\x00\x01").expect("write binary");
        let documents = readme_documents(&root);
        assert_eq!(documents.len(), 1);
        let (name, text) = documents.first().expect("one readme document");
        assert_eq!(name, "readme.txt");
        assert_eq!(text, "hello");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
