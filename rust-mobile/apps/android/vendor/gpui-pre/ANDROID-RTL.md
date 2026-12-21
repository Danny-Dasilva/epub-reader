# Android GPUI mixed-direction candidate

This is an Android-workspace-only patch of `gpui-pre` 0.3.6 (Apache-2.0).
The companion `gpui-pre-wgpu` patch carries Cosmic's actual glyph cluster
boundaries, advances and direction into the paint path. For text with RTL
glyphs, a known width, no paragraph separators, and either no `max_lines` or a
line cap large enough to contain the entire shaped result, Cosmic also
performs wrapping before GPUI paints the resulting glyphs. Background and
foreground decoration require complete shaped-cluster coverage. They do not
guess a rectangle for a partially covered ligature.
The wrapped-layout cache key includes the requested maximum line count, so a
clamped label cannot reuse a differently wrapped full paragraph (or vice versa).

This is pre-alpha. RTL text that exceeds `max_lines`, has paragraph separators, or uses a
backend without cluster data retains upstream behavior; that fallback is not
guaranteed to render or highlight correctly. The upstream public
`LineLayout::split_at` API still assumes logical source ordering and is not
correct for some mixed-direction lines. A source search found no non-test
caller in the pinned Android GPUI Mobile/Kit sources, but callers added later
must not rely on it for mixed-direction text. Caret APIs also do not expose
bidi affinity. iOS, desktop, different system fonts and physical-device
performance have not been validated; their dependency graphs are unchanged.

The patch originated in `rust-mobile/prototypes/highlight/rtl-experiment`,
where `run.sh` exercises real Cosmic shaping, painting, hit tests and wrap
comparisons with a separate reference layout. Android emulator checks and
their exact APK hashes are documented alongside the build results. English
speech models do not establish Arabic speech or acoustic word alignment.
