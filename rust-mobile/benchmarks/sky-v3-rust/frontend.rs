//! Single-threaded probe wrapper around the shared Sky frontend.
#[path = "../../crates/reader-tts/src/sky_frontend.rs"]
mod shared;
pub use shared::{boundary_pause_ms, normalize, split_text};
use libloading::Library;
use std::{error::Error, ffi::{CStr, CString, c_char, c_int, c_void}, path::Path};

type Initialize = unsafe extern "C" fn(c_int, c_int, *const c_char, c_int) -> c_int;
type SetVoice = unsafe extern "C" fn(*const c_char) -> c_int;
type Convert = unsafe extern "C" fn(*mut *const c_void, c_int, c_int) -> *const c_char;

pub struct Frontend { _library: Library, set_voice: SetVoice, convert: Convert }
impl Frontend {
    pub fn load(library: impl AsRef<Path>, data_parent: impl AsRef<Path>) -> Result<Self, Box<dyn Error>> {
        let data = CString::new(data_parent.as_ref().to_string_lossy().as_bytes())?;
        let library = unsafe { Library::new(library.as_ref())? };
        let (init, set_voice, convert): (Initialize, SetVoice, Convert) = unsafe {
            (*library.get(b"espeak_Initialize\0")?, *library.get(b"espeak_SetVoiceByName\0")?, *library.get(b"espeak_TextToPhonemes\0")?)
        };
        if unsafe { init(2, 0, data.as_ptr(), 0x8000) } <= 0 { return Err("eSpeak initialization failed".into()); }
        Ok(Self { _library: library, set_voice, convert })
    }

    pub fn phonemize(&self, text: &str) -> Result<String, Box<dyn Error>> {
        if unsafe { (self.set_voice)(c"en-us".as_ptr()) } != 0 { return Err("eSpeak voice unavailable".into()); }
        shared::phonemize_with(text, |piece| {
            let input = CString::new(piece)?;
            let mut cursor = input.as_ptr().cast::<c_void>();
            let mut clauses = Vec::new();
            while !cursor.is_null() {
                let before = cursor;
                let result = unsafe { (self.convert)(&mut cursor, 1, 2) };
                if result.is_null() { break; }
                let clause = unsafe { CStr::from_ptr(result) }.to_str()?.trim();
                if !clause.is_empty() { clauses.push(clause.to_owned()); }
                if cursor == before { return Err("eSpeak cursor did not advance".into()); }
            }
            Ok(clauses.join(" "))
        })
    }
}
