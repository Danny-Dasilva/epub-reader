//! Identity and arithmetic for the versioned idle voice-selection probe.
use std::{fs, path::{Path, PathBuf}, time::UNIX_EPOCH};

/// Changing probe semantics must invalidate persisted results.
pub const VERSION: u64 = 2;

const PHONON_FILES: [&str; 4] = [
    "model.q8.gguf", "config.json", "tokenizer.json", "default-voice.safetensors",
];

/// Auto selection must not offer a partially installed checkpoint as a usable
/// voice. This is a presence check; loading still validates the file contents.
pub fn phonon_complete(phonon: &Path) -> bool {
    PHONON_FILES.iter().all(|name| phonon.join(name).is_file())
}

/// Sky also needs the bundled eSpeak frontend. Presence is only a quick
/// eligibility check; model and pronunciation contents are validated on load.
#[cfg(any(feature = "experimental-sky", test))]
pub fn sky_complete(sky: &Path, espeak: &Path, data_root: &Path) -> bool {
    let data = data_root.join("espeak-ng-data");
    ["config.json", "symbols.json", "onnx/duration.onnx", "onnx/decode.onnx"]
        .iter().all(|name| sky.join(name).is_file())
        && espeak.is_file()
        && ["en_dict", "phondata", "phonindex", "phontab"]
            .iter().all(|name| data.join(name).is_file())
        && data.join("voices").is_dir()
}

/// All files affecting the measured synthesis and CTC path must exist and be
/// regular files. Paths and metadata are deliberately retained in the key so a
/// replacement invalidates the result without hashing large model weights.
pub fn inspect(phonon: &Path, aligner: &Path) -> Option<Vec<String>> {
    let paths: Vec<PathBuf> = PHONON_FILES
        .into_iter().map(|name| phonon.join(name))
        .chain(["model_int8.onnx", "vocab.json"].into_iter().map(|name| aligner.join(name)))
        .collect();
    paths.into_iter().map(|path| {
        let metadata = fs::metadata(&path).ok()?;
        if !metadata.is_file() { return None; }
        let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos();
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            format!("{}:{}:{}:{}:{}", metadata.dev(), metadata.ino(), metadata.ctime(), metadata.ctime_nsec(), metadata.len())
        };
        #[cfg(not(unix))]
        let identity = metadata.len().to_string();
        Some(format!("{}|{}|{}", path.display(), modified, identity))
    }).collect()
}

pub fn real_time_factor(elapsed_seconds: f64, frames: usize, rate: u32) -> Option<f64> {
    if !elapsed_seconds.is_finite() || elapsed_seconds < 0. || frames == 0 || rate == 0 {
        return None;
    }
    let result = elapsed_seconds / (frames as f64 / rate as f64);
    result.is_finite().then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_measurements_fail_closed() {
        assert_eq!(real_time_factor(1., 24_000, 24_000), Some(1.));
        assert_eq!(real_time_factor(1., 0, 24_000), None);
        assert_eq!(real_time_factor(1., 1, 0), None);
        assert_eq!(real_time_factor(f64::NAN, 24_000, 24_000), None);
        assert_eq!(real_time_factor(-1., 24_000, 24_000), None);
    }

    #[test]
    fn replacing_alignment_or_voice_files_invalidates_the_key() {
        let unique = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("narrator-probe-key-{}-{unique}", std::process::id()));
        let voice = root.join("voice");
        let align = root.join("align");
        fs::create_dir_all(&voice).unwrap();
        fs::create_dir_all(&align).unwrap();
        for name in PHONON_FILES {
            fs::write(voice.join(name), b"x").unwrap();
        }
        assert!(phonon_complete(&voice));
        for name in PHONON_FILES {
            fs::remove_file(voice.join(name)).unwrap();
            assert!(!phonon_complete(&voice), "missing {name} was accepted");
            fs::write(voice.join(name), b"x").unwrap();
        }
        for name in ["model_int8.onnx", "vocab.json"] { fs::write(align.join(name), b"x").unwrap(); }
        let original = inspect(&voice, &align).unwrap();
        fs::write(align.join("vocab.json"), b"new vocab").unwrap();
        let changed = inspect(&voice, &align).unwrap();
        assert_ne!(original, changed);
        fs::remove_file(voice.join("config.json")).unwrap();
        assert!(!phonon_complete(&voice));
        assert!(inspect(&voice, &align).is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn sky_requires_all_model_and_frontend_assets() {
        let unique = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("narrator-sky-probe-{}-{unique}", std::process::id()));
        let sky = root.join("sky");
        let data_root = root.join("data");
        let data = data_root.join("espeak-ng-data");
        let espeak = root.join("libespeak-ng.so");
        fs::create_dir_all(sky.join("onnx")).unwrap();
        fs::create_dir_all(data.join("voices")).unwrap();
        let files = [sky.join("config.json"), sky.join("symbols.json"),
            sky.join("onnx/duration.onnx"), sky.join("onnx/decode.onnx"), espeak.clone(),
            data.join("en_dict"), data.join("phondata"), data.join("phonindex"), data.join("phontab")];
        for path in &files { fs::write(path, b"x").unwrap(); }
        assert!(sky_complete(&sky, &espeak, &data_root));
        for path in &files {
            fs::remove_file(path).unwrap();
            assert!(!sky_complete(&sky, &espeak, &data_root), "missing {}", path.display());
            fs::write(path, b"x").unwrap();
        }
        fs::remove_dir(data.join("voices")).unwrap();
        assert!(!sky_complete(&sky, &espeak, &data_root));
        fs::remove_dir_all(root).unwrap();
    }
}
