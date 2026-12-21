# Isolated host resize notification

The actor63 host took its resize callback out of window state while invoking
it. A resize or density update that arrived during the invocation could find
no callback and be discarded, leaving GPUI notified of older geometry. This
is a source-derived reentrant or concurrent interleaving; it has not been
reproduced on Android.

The isolated prototype now records a pending notification under the window
lock. Only one callback runs at a time; updates during that callback are
coalesced and the latest stored dimensions and density are delivered after it
returns. The callback still executes outside the window lock, and replacing a
callback during dispatch preserves the replacement. The normal production
host is unchanged.

Two standalone tests of the pending/dispatch policy passed, including repeated
reentrant requests and callback absence/replacement. An offline locked
Android ARM64 release `cargo check` passed for the isolated actor63 app using
Rust 1.97.1 and NDK 27.1.12297006. A headless-window reentrant callback test
was added but has not been run; the application compile check does not compile
or execute tests. The [source hashes](source-hashes.sha256) cover only the two
modified files, not dependencies or toolchain provenance.

This does not establish Android callback ordering, rendered pixels, actual
touch behavior, or physical-device behavior. It does not fix the production
activity relaunch failure, uncertain GPU retirement, asynchronous IME edit
acknowledgment, or the prototype's surface-timeout fail-stop behavior.
