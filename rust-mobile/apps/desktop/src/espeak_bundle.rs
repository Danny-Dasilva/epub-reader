//! Select a matching eSpeak library and data, while honoring explicit settings.
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

fn select(
    library: Option<OsString>,
    data: Option<OsString>,
    bundle: Option<OsString>,
    executable: Option<&Path>,
) -> Result<(PathBuf, Option<PathBuf>), String> {
    if let Some(library) = library {
        let library = PathBuf::from(library);
        if !library.is_file() {
            return Err(format!(
                "eSpeak NG library not found at {}; check NARRATOR_ESPEAK_LIBRARY",
                library.display()
            ));
        }
        return Ok((library, data.map(PathBuf::from)));
    }
    let root = match bundle {
        Some(bundle) => PathBuf::from(bundle),
        None => executable
            .ok_or("Cannot locate the desktop executable")?
            .parent()
            .ok_or("Cannot locate the desktop executable")?
            .join("espeak"),
    };
    let library = root.join(format!(
        "{}espeak-ng{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    ));
    if !library.is_file() || (data.is_none() && !root.join("espeak-ng-data").is_dir()) {
        return Err(format!("eSpeak bundle missing library or required espeak-ng-data in {}; provision a bundle or set NARRATOR_ESPEAK_LIBRARY", root.display()));
    }
    Ok((library, Some(data.map(PathBuf::from).unwrap_or(root))))
}

pub fn resolve() -> Result<(PathBuf, Option<PathBuf>), String> {
    let library = std::env::var_os("NARRATOR_ESPEAK_LIBRARY");
    let bundle = std::env::var_os("NARRATOR_ESPEAK_BUNDLE");
    let executable = if library.is_none() && bundle.is_none() {
        Some(std::env::current_exe().map_err(|e| e.to_string())?)
    } else {
        None
    };
    select(
        library,
        std::env::var_os("NARRATOR_ESPEAK_DATA"),
        bundle,
        executable.as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_library_is_never_replaced_by_bundle() {
        let missing = OsString::from("/missing/narrator-explicit-espeak.so");
        let error = select(Some(missing), None, Some(OsString::from("/unused")), None).unwrap_err();
        assert!(error.contains("NARRATOR_ESPEAK_LIBRARY"));
    }
    #[test]
    fn incomplete_bundle_fails_without_system_fallback() {
        let error = select(
            None,
            None,
            Some(OsString::from("/missing/narrator-bundle")),
            None,
        )
        .unwrap_err();
        assert!(error.contains("bundle missing"));
    }
    #[test]
    fn complete_bundle_and_explicit_data_are_selected() {
        let temp =
            std::env::temp_dir().join(format!("narrator-espeak-selection-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let root = temp.join("espeak");
        std::fs::create_dir_all(root.join("espeak-ng-data")).unwrap();
        let lib = root.join(format!(
            "{}espeak-ng{}",
            std::env::consts::DLL_PREFIX,
            std::env::consts::DLL_SUFFIX
        ));
        std::fs::write(&lib, b"").unwrap();
        let exe = temp.join("app");
        assert_eq!(
            select(None, None, None, Some(&exe)).unwrap(),
            (lib.clone(), Some(root.clone()))
        );
        assert_eq!(
            select(Some(lib.clone().into_os_string()), None, None, None).unwrap(),
            (lib.clone(), None)
        );
        assert_eq!(
            select(
                Some(lib.clone().into_os_string()),
                Some(OsString::from("/custom/data")),
                None,
                None
            )
            .unwrap(),
            (lib.clone(), Some(PathBuf::from("/custom/data")))
        );
        // Explicit data replaces the bundle's data, even when that bundle
        // has no data of its own. The frontend validates the chosen path.
        std::fs::remove_dir(root.join("espeak-ng-data")).unwrap();
        assert_eq!(
            select(
                None,
                Some(OsString::from("/custom/data")),
                Some(root.into_os_string()),
                None
            )
            .unwrap(),
            (lib, Some(PathBuf::from("/custom/data")))
        );
        std::fs::remove_dir_all(temp).unwrap();
    }
}
