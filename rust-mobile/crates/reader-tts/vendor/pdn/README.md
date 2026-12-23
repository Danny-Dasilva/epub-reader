# mesm-tts engine

Heart v4 is published only for the WebAssembly engine in
<https://huggingface.co/mesmertech/mesm-tts> (Apache-2.0, revision
`40a3b2a`). This is that engine translated to C, so the apps run it as native code.

- `pdn.c`, `pdn.h`: `web/v3/engine/pdn.wasm` through wabt 1.0.42:
  `wasm2c --module-name=pdn pdn.wasm -o pdn.c`. Do not edit them.
- `wasm-rt*`: the runtime from the same wabt release (Apache-2.0).
- `simde/wasm/simd128.h`: SIMDe 0.8.2, amalgamated (MIT; the notice is in the file).
- `engine.c`: the few calls the Rust side makes. Memory accesses are checked, and a
  failed check returns an error instead of ending the app.

`FRAME_MAP` in `engine.c` is the address where this exact build keeps its
frame-to-phoneme map, which gives the word timing. Find it again after updating the engine. The Rust side
drops the timing if the map does not add up to the audio.
