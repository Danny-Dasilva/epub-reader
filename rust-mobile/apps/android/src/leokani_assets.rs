//! Optional contextual pronunciation files installed with Leokani.
use std::path::Path;

pub const CONTEXT_FILES: [&str; 5] = [
    "context.onnx", "oov-encoder.onnx", "oov-decoder.onnx",
    "leokani-g2p.data", "leokani-g2p-words.data",
];

pub fn context_files_missing(model_dir: &Path) -> bool {
    let directory = model_dir.join("g2p");
    CONTEXT_FILES.iter().any(|name| !directory.join(name).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_and_complete_pronunciation_installations() {
        let root = std::env::temp_dir().join(format!("narrator-g2p-test-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let g2p = root.join("g2p");
        std::fs::create_dir_all(&g2p).unwrap();
        assert!(context_files_missing(&root));
        for name in CONTEXT_FILES { std::fs::write(g2p.join(name), b"test").unwrap(); }
        assert!(!context_files_missing(&root));
        std::fs::remove_file(g2p.join(CONTEXT_FILES[2])).unwrap();
        std::fs::create_dir(g2p.join(CONTEXT_FILES[2])).unwrap();
        assert!(context_files_missing(&root));
        std::fs::remove_dir_all(root).unwrap();
    }
}
