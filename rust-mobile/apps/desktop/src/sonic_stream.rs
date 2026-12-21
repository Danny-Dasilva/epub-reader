//! Experimental Sonic stream. Not connected to reader playback.
//!
//! The caller supplies a vetted shared library. Input is split into bounded
//! writes and output is drained immediately; this bounds our Rust buffers but
//! does not assert a bound on Sonic's own internal allocation. No flush occurs
//! between chunks, because that can distort speech at chunk boundaries.
use libloading::Library;
use std::{ffi::{c_float, c_int, c_void}, path::Path, ptr::NonNull};

const INPUT_CHUNK: usize = 4096;
const OUTPUT_CHUNK: usize = 4096;
type Create = unsafe extern "C" fn(c_int, c_int) -> *mut c_void;
type Destroy = unsafe extern "C" fn(*mut c_void);
type Set = unsafe extern "C" fn(*mut c_void, c_float);
type Write = unsafe extern "C" fn(*mut c_void, *const c_float, c_int) -> c_int;
type Read = unsafe extern "C" fn(*mut c_void, *mut c_float, c_int) -> c_int;
type Available = unsafe extern "C" fn(*mut c_void) -> c_int;
type Flush = unsafe extern "C" fn(*mut c_void) -> c_int;

pub struct SonicStream {
    // Drop calls destroy before this library is unloaded.
    _library: Library,
    stream: NonNull<c_void>,
    destroy: Destroy,
    set_speed: Set,
    write: Write,
    read: Read,
    available: Available,
    flush: Flush,
    ended: bool,
}

impl SonicStream {
    /// # Safety
    /// `path` must identify a trusted binary implementing the Sonic C ABI.
    pub unsafe fn load(path: &Path, sample_rate: u32, speed_percent: u32) -> Result<Self, String> {
        if !(8_000..=192_000).contains(&sample_rate) || !(50..=200).contains(&speed_percent) {
            return Err("Invalid Sonic sample rate or playback speed".into());
        }
        // SAFETY: the explicit path is supplied by the caller, which must
        // choose a trusted Sonic-compatible binary for the current platform.
        let library = unsafe { Library::new(path) }.map_err(|error| error.to_string())?;
        // SAFETY: these signatures match Sonic's published C API. Keep the
        // library alive for every copied function pointer and stream call.
        let (create, destroy, set_speed, set_pitch, write, read, available, flush):
            (Create, Destroy, Set, Set, Write, Read, Available, Flush) = unsafe {
                (*library.get(b"sonicCreateStream\0").map_err(|e| e.to_string())?,
                 *library.get(b"sonicDestroyStream\0").map_err(|e| e.to_string())?,
                 *library.get(b"sonicSetSpeed\0").map_err(|e| e.to_string())?,
                 *library.get(b"sonicSetPitch\0").map_err(|e| e.to_string())?,
                 *library.get(b"sonicWriteFloatToStream\0").map_err(|e| e.to_string())?,
                 *library.get(b"sonicReadFloatFromStream\0").map_err(|e| e.to_string())?,
                 *library.get(b"sonicSamplesAvailable\0").map_err(|e| e.to_string())?,
                 *library.get(b"sonicFlushStream\0").map_err(|e| e.to_string())?)
            };
        let stream = NonNull::new(unsafe { create(sample_rate as c_int, 1) })
            .ok_or("Could not create Sonic stream")?;
        unsafe { set_speed(stream.as_ptr(), speed_percent as f32 / 100.); set_pitch(stream.as_ptr(), 1.); }
        Ok(Self { _library: library, stream, destroy, set_speed, write, read, available, flush, ended: false })
    }

    /// Change the rate without flushing the stream. Sonic may still have
    /// buffered input from the preceding rate; this call does not establish
    /// a source-to-output timestamp or promise a sample-exact transition.
    pub fn set_speed(&mut self, speed_percent: u32) -> Result<(), String> {
        if self.ended { return Err("Sonic stream has ended".into()); }
        if !(50..=200).contains(&speed_percent) { return Err("Invalid Sonic playback speed".into()); }
        unsafe { (self.set_speed)(self.stream.as_ptr(), speed_percent as f32 / 100.); }
        Ok(())
    }

    fn drain(&mut self, emit: &mut impl FnMut(&[f32]) -> Result<(), String>) -> Result<(), String> {
        let mut output = [0f32; OUTPUT_CHUNK];
        loop {
            let available = unsafe { (self.available)(self.stream.as_ptr()) };
            if available < 0 { return Err("Sonic returned an invalid output count".into()); }
            if available == 0 { return Ok(()); }
            let requested = (available as usize).min(output.len());
            let count = unsafe { (self.read)(self.stream.as_ptr(), output.as_mut_ptr(), requested as c_int) };
            if count <= 0 || count as usize > requested { return Err("Sonic output stalled or exceeded the buffer".into()); }
            if output[..count as usize].iter().any(|sample| !sample.is_finite()) {
                return Err("Sonic produced non-finite audio".into());
            }
            emit(&output[..count as usize])?;
        }
    }

    pub fn push(&mut self, input: &[f32], mut emit: impl FnMut(&[f32]) -> Result<(), String>) -> Result<(), String> {
        if self.ended { return Err("Sonic stream has ended".into()); }
        if input.iter().any(|sample| !sample.is_finite() || !(-1.0..=1.0).contains(sample)) {
            return Err("Sonic input must be finite audio between -1 and 1".into());
        }
        for chunk in input.chunks(INPUT_CHUNK) {
            if unsafe { (self.write)(self.stream.as_ptr(), chunk.as_ptr(), chunk.len() as c_int) } == 0 {
                self.ended = true;
                return Err("Sonic could not accept audio".into());
            }
            if let Err(error) = self.drain(&mut emit) { self.ended = true; return Err(error); }
        }
        Ok(())
    }

    pub fn finish(&mut self, mut emit: impl FnMut(&[f32]) -> Result<(), String>) -> Result<(), String> {
        if self.ended { return Err("Sonic stream has ended".into()); }
        self.ended = true;
        if unsafe { (self.flush)(self.stream.as_ptr()) } == 0 { return Err("Sonic could not finish audio".into()); }
        self.drain(&mut emit)
    }
}

impl Drop for SonicStream {
    fn drop(&mut self) { unsafe { (self.destroy)(self.stream.as_ptr()); } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires NARRATOR_SONIC_TEST_LIB pointing to a Sonic shared library"]
    fn streams_without_chunk_flushes_and_finishes_once() {
        let path = std::env::var_os("NARRATOR_SONIC_TEST_LIB").expect("Sonic library path");
        let mut stream = unsafe { SonicStream::load(Path::new(&path), 24_000, 150) }.unwrap();
        let input: Vec<_> = (0..24_000).map(|i| (i as f32 * 0.05).sin() * 0.2).collect();
        let mut output = Vec::new();
        for chunk in input.chunks(480) { stream.push(chunk, |part| { output.extend_from_slice(part); Ok(()) }).unwrap(); }
        stream.finish(|part| { output.extend_from_slice(part); Ok(()) }).unwrap();
        assert!((15_000..17_000).contains(&output.len()), "unexpected output length {}", output.len());
        assert!(output.iter().all(|value| value.is_finite()));
        assert!(stream.finish(|_| Ok(())).is_err());
        assert!(stream.push(&[0.], |_| Ok(())).is_err());
    }

    #[test]
    #[ignore = "requires NARRATOR_SONIC_TEST_LIB pointing to a Sonic shared library"]
    fn rejects_invalid_input_and_stops_after_sink_failure() {
        let path = std::env::var_os("NARRATOR_SONIC_TEST_LIB").expect("Sonic library path");
        assert!(unsafe { SonicStream::load(Path::new(&path), 24_000, 0) }.is_err());
        let mut stream = unsafe { SonicStream::load(Path::new(&path), 24_000, 100) }.unwrap();
        assert!(stream.set_speed(49).is_err());
        assert!(stream.set_speed(201).is_err());
        assert!(stream.push(&[f32::NAN], |_| Ok(())).is_err());
        assert!(stream.push(&[0.1; 4096], |_| Err("sink stopped".into())).is_err());
        assert!(stream.push(&[0.1], |_| Ok(())).is_err());
    }

    #[test]
    #[ignore = "requires NARRATOR_SONIC_TEST_LIB pointing to a Sonic shared library"]
    fn changes_rate_continuously_without_changing_tone_pitch() {
        let path = std::env::var_os("NARRATOR_SONIC_TEST_LIB").expect("Sonic library path");
        let mut stream = unsafe { SonicStream::load(Path::new(&path), 24_000, 100) }.unwrap();
        let mut output = Vec::new();
        for (segment, speed) in [100, 200, 50].into_iter().enumerate() {
            stream.set_speed(speed).unwrap();
            let input: Vec<_> = (0..24_000).map(|i| {
                ((segment * 24_000 + i) as f32 * std::f32::consts::TAU * 440. / 24_000.).sin() * 0.2
            }).collect();
            for part in input.chunks(480) {
                stream.push(part, |chunk| { output.extend_from_slice(chunk); Ok(()) }).unwrap();
            }
        }
        stream.finish(|chunk| { output.extend_from_slice(chunk); Ok(()) }).unwrap();
        // Rate changes can affect samples buffered at each boundary; allow
        // 150 ms around the nominal 3.5 s duration rather than inventing an
        // exact input/output anchor at the setter call.
        assert!((80_400..=87_600).contains(&output.len()), "unexpected length {}", output.len());
        let crossings = output.windows(2).filter(|pair| pair[0] <= 0. && pair[1] > 0.).count();
        let frequency = crossings as f64 * 24_000. / output.len() as f64;
        assert!((425.0..455.0).contains(&frequency), "unexpected pitch {frequency}");
        assert!(output.iter().all(|v| v.is_finite() && v.abs() <= 1.));
        assert!(stream.set_speed(100).is_err());
    }

    #[test]
    #[ignore = "requires NARRATOR_SONIC_TEST_LIB pointing to a Sonic shared library"]
    fn unity_rate_preserves_samples_across_chunk_boundaries() {
        let path = std::env::var_os("NARRATOR_SONIC_TEST_LIB").expect("Sonic library path");
        let mut stream = unsafe { SonicStream::load(Path::new(&path), 24_000, 100) }.unwrap();
        let input: Vec<_> = (0..12_345).map(|i| (i as f32 * 0.031).sin() * 0.2).collect();
        let mut output = Vec::new();
        for chunk in input.chunks(317) { stream.push(chunk, |part| { output.extend_from_slice(part); Ok(()) }).unwrap(); }
        stream.finish(|part| { output.extend_from_slice(part); Ok(()) }).unwrap();
        assert_eq!(input.len(), output.len());
        let maximum_error = input.iter().zip(&output).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
        assert!(maximum_error < 0.0001, "unity-rate sample error {maximum_error}");
    }
}
