# Sky duration-to-decoder tensor handoff

The Rust Sky backend now passes the three validated duration-graph output
tensors directly to the decoder instead of copying them into new vectors and
new tensors. Noise remains separately generated. Dimensions and finite values
are still checked before decoder invocation.

On the host, the existing two multi-chunk fixtures from
`../sky-v3-chunks-host-2026-11-11/` were generated with the same model, native
eSpeak and ONNX Runtime 1.23. Both resulting f32 PCM files matched the prior
Rust fixtures byte-for-byte:

- prose: `bd45bbc17e3d48989f3fa0ca093025ac5609c90c6bd2ef11d3eb0c03d060d471`
- numeric: `64a9775d76b6432d29f9ac650b159f14c722a9116df999d012b381730ff206d6`

The default Android release cross-check also passed. Host ONNX Runtime again
emitted duplicate-schema warnings, as noted by the earlier fixture record.
No Android runtime, memory, throughput, audible, or alignment measurement was
made for this change; no performance gain is claimed from these checks.
