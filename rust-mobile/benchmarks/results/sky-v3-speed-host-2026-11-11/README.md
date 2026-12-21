# Sky v3 generation-speed graph comparison

On 2026-11-11, the shared Rust Sky graph code and the web WASM reference ran
the fixed single-chunk text “The bright lighthouse shines.” on the host with
seed 0. The native path used eSpeak NG and ONNX Runtime 1.23; the web path used
the existing web frontend and onnxruntime-web 1.23.2. Both applied the same
edge fade and sampled at 24 kHz.

| Generation speed | Frames per side | Samples per side | Maximum absolute difference | RMS difference | Correlation |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0.9× | 217 | 55,552 | 7.182e-6 | 3.677e-7 | 0.999999999958 |
| 1.5× | 148 | 37,888 | 4.604e-6 | 2.866e-7 | 0.999999999977 |

PCM SHA-256 values:

- `rust-90.f32`: `315abe1f419af2aac44619a9d99be15698bda41054e5841c4878a2e36c4079ab`
- `web-90.f32`: `1ded3f21cd82651f5893ddc821d00e7d77728bd076df9418716b1b3ac642d746`
- `rust-150.f32`: `7ec73ec07aeca07edc9676cc3a3002eccfe15fbddef26581967bd855377146fa`
- `web-150.f32`: `d8ca8920c6b9c61c8d4356729bb7ecaca06b09ffa689d5a2a72a8be307bde775`

The native host runtime emitted duplicate operator-schema registration
warnings; inference completed, but the cause is unresolved. This is one
fixture at two speeds, not a mobile performance, listening, timing-accuracy,
multi-chunk, cancellation or reader-integration test.
