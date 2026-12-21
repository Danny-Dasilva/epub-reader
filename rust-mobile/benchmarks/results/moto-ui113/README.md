# Moto library-removal smoke — 2026-11-11

The isolated `android-ui113` benchmark-feature debug APK built successfully, passed packaged asset verification, and was installed on the Moto G 5G 2025 as an update without clearing app data. The existing Rust library test `remove_updates_index_and_deletes_book` passed. The current Android source also passed the metadata type-check.

The app's library directory contained no existing index before the test. A uniquely named copy of the synthetic two-chapter EPUB (SHA-256 `a6286fbe9c6815c7af9e0d3711557cc2e30de61790bdfd9ef6126c30fd20ab99`) was placed in Downloads and imported through the Android document picker. In the library, choosing Remove displayed `confirm.png`; choosing Cancel retained the book (`cancel.png`). Confirming a second time produced `removed.png`, and the persisted library index contained zero entries. The temporary Downloads copy was hash-verified and removed after the test. No other book was selected for deletion.

This validates one local EPUB on one device and the normal cancel/confirm path. It does not cover process death during deletion, file permission or storage failures, imported JSON books, accessibility, or competing operations. The device again showed the previously recorded native-library 16 KB compatibility warning; it was dismissed for the session only.
