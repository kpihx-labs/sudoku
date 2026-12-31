# Changelog

## Unreleased

- Share the Rust generator, logical solver, and game state between native and WebAssembly clients.
- Add JSON variants, explanatory hints, full undo and redo, and configuration-scoped rankings.
- Replace terminal frame clears with differential rendering and add a responsive browser client with local saves and themes.

## Prototype status - 2026-12-29

- Isolated to prototype stage; uninstalled from this PC (trash-safe removal of `~/.cargo/bin/sudoku` and any config/data dirs).
- Documented required redesign in TODO.md: fix terminal flickering (`scintillement`), make controls intuitive with clear visible inline help & shortcuts around the grid, and raise terminal UI polish to high-craft quality.

## 1.0.0 - 2026-11-05

- Ship an original bitmask/MRV Sudoku solver and unique symmetric puzzle generator.
- Add easy, medium, hard, expert, deterministic generation, and shell solver modes.
- Add a responsive terminal game with rich pencil grids, conflicts, matching-value highlights, undo, notes, and hints.
- Freeze solved boards and persist independently ranked best solves per difficulty.
- Add strict local checks, dual-remote release, and native Cargo installation.
