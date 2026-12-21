`xn-gemm-common` 0.20.2 is vendored from crates.io under its included license.
The four AArch64 FP16 assembly helper functions have explicit
`#[target_feature(enable = "neon,fp16")]` annotations. Without those annotations,
Android baseline AArch64 builds fail in LLVM assembly. The crate's NeonFp16
selection already checks CPU features at runtime. This patch has not yet been
validated on a device lacking FP16 and must receive such testing before release.

`gpui-pre` 0.3.6 is vendored under its included Apache-2.0 license for an
Android-scoped mixed-direction layout and decoration candidate. See
`gpui-pre/ANDROID-RTL.md` for its supported cases and unresolved limitations.
The companion `gpui-pre-wgpu` carries the Cosmic text-backend portion and the
existing script-specific font fix. Desktop dependencies are not patched.
