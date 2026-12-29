# TODO

## Status: Prototype (not installed on this PC)

`sudoku` is **isolated at prototype stage**. The installed `~/.cargo/bin/sudoku` binary was removed with trash-safe `rm`, and no config/data directories are installed. The v1.0.0 code is kept here as a working research prototype only — **do not reinstall or present it as a finished product** until the redesign below is complete.

## Required redesign before any reinstall or next release

1. **Fix terminal flickering (`scintillement`).**
   Replace the current full-frame repaint loop with proper double-buffering and/or differential rendering: retain a screen back-buffer, write only changed cells/attributes, avoid full-screen clears between frames, and decouple redraws from event polling and timer updates so cursor motion, pencil toggles, and the clock never flash the terminal. Verify on multiple terminal sizes and emulators.

2. **Make controls intuitive and add clear, visible inline help & shortcuts around the grid.**
   Provide a persistent, always-visible shortcut legend / help strip around the 9×9 grid (navigation, digits, pencil mode, auto-notes, erase, undo, hint, scores, new/replay, quit) with contextual prompts for the current mode. The keybindings themselves should be intuitive and discoverable without pressing `?` or consulting the README, and must degrade cleanly on compact terminals.

3. **Raise terminal UI polish to high-craft quality.**
   Redesign the visual hierarchy of the grid and surrounding panels: deliberate box-drawing and 3×3 block separators, refined spacing and alignment, consistent given/entered/selected/matching/conflict/pencil-mark styling, clear status and difficulty/time display, legible completion and help overlays, and careful color/contrast choices for both light and dark palettes. Every layout size should look intentional, not merely functional.

## Deferred until after the redesign

- Add human-technique explanations after the current direct hint system accumulates play feedback.
- Add optional import/export from the interactive game without complicating the default interface.
