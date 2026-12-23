# Local event delivery patch

Based on AccessKit Android 0.7.5. `src/event.rs` checks whether accessibility is enabled, skips delivery when the view has no parent, and clears a Java exception if delivery races with accessibility being disabled. This addresses an observed emulator crash; it is not a complete audit of JNI exception handling or lifecycle safety. The approach is informed by later upstream AccessKit Android event handling.

The local adapter also maps enabled and clickable states, rejects activation
of disabled nodes, supports slider value actions, and reports explicit or
expanded/collapsed state descriptions on Android 11 and later. These changes
are experimental; the bridge remains off in the normal Android build.

The app draws the whole window while its view is laid out inside the system
bars. Node bounds therefore start at the window (`node.rs`), and hover events
are moved from the view to the window (`inject.rs`).
