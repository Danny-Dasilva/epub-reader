//! Plain-language explanations for import and open errors.
//!
//! Errors stay strings, so callers can log the technical text unchanged. The
//! ones that need their own explanation contain a constant defined here.

pub const COPY_PROTECTED: &str = "EPUB is copy-protected";
pub const NO_READABLE_TEXT: &str = "No readable chapters found in this EPUB.";
pub const BACKUP_DAMAGED: &str = "invalid Narrator backup";
pub const BACKUP_TOO_NEW: &str = "unsupported Narrator backup version";
pub const BACKUP_TOO_LARGE: &str = "Narrator backup exceeds size limit";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    CopyProtected,
    /// Damaged, or not an EPUB at all.
    Damaged,
    TooLarge,
    NoReadableText,
    StorageFull,
    BackupDamaged,
    BackupTooNew,
    Other,
}

impl Problem {
    /// Classify an error from importing, opening or restoring books. Text that
    /// the caller added around the error does not matter.
    pub fn of(error: &str) -> Self {
        let has = |parts: &[&str]| parts.iter().any(|part| error.contains(part));
        // The standard library ends every system error with its number: no
        // space and over quota on Linux and Android, then no space on Windows.
        if has(&["(os error 28)", "(os error 122)", "(os error 112)"]) { Self::StorageFull }
        else if has(&[COPY_PROTECTED, "Password required to decrypt"]) { Self::CopyProtected }
        else if has(&[NO_READABLE_TEXT]) { Self::NoReadableText }
        else if has(&[BACKUP_TOO_NEW]) { Self::BackupTooNew }
        else if has(&[BACKUP_TOO_LARGE, "exceeds size limit", "size exceeds limit", "exceeds read limit", "EPUB too large", "exceeds background read limit", "complexity limit exceeded"]) { Self::TooLarge }
        else if has(&[BACKUP_DAMAGED]) { Self::BackupDamaged }
        else if has(&["EPUB parse cancelled"]) { Self::Other }
        else if has(&["EPUB", "invalid ZIP", "invalid stored book"]) { Self::Damaged }
        else { Self::Other }
    }

    /// One sentence to show to the reader.
    pub fn message(self) -> &'static str {
        match self {
            Self::CopyProtected => "This book is copy-protected, so Narrator cannot open it; try a copy without protection.",
            Self::Damaged => "This file is damaged or is not an EPUB book, so try downloading it again.",
            Self::TooLarge => "This file is too large for Narrator to open.",
            Self::NoReadableText => "Narrator found no text to read in this book.",
            Self::StorageFull => "Your device is out of storage, so free up some space and try again.",
            Self::BackupDamaged => "This backup is damaged or incomplete, so try another copy of it.",
            Self::BackupTooNew => "This backup comes from a newer version of Narrator, so update the app and try again.",
            Self::Other => "Something went wrong with this book, so try adding it again.",
        }
    }
}

/// One plain sentence for any import or open error.
pub fn explain(error: &str) -> &'static str { Problem::of(error).message() }
