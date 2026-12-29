# Runtime Contract

> **Status: Prototype (not installed on this PC).** This contract documents the v1.0.0 prototype behavior and is **subject to redesign** before any reinstall or next release. Required redesign: fix terminal flickering (`scintillement`), make controls intuitive with clear visible inline help & shortcuts around the grid, and raise terminal UI polish to high-craft quality. See [TODO.md](TODO.md).

## Engine

- Every generated puzzle has exactly one solution.
- Clue removals are 180-degree symmetric and revalidated after each removal.
- Solving chooses the empty cell with the fewest candidates and uses row/column/box bitmasks.
- Solution counting stops at its requested limit.
- Seeded generation is reproducible.

## Game

- Given cells are immutable.
- Entered conflicts and incorrect values remain visible in red rather than being silently rejected.
- Undo restores both a cell value and its pencil marks.
- Auto-notes use current legal candidates; placing a correct value clears that candidate from peers.
- The solved board remains visible under a completion overlay until explicit action.

## Interface and persistence

- A compact terminal shows all 81 cells; larger terminals expand to 3×3 pencil grids.
- Keyboard operation is complete without a mouse.
- Terminal raw mode, alternate screen, cursor, and mouse capture are restored on exit.
- Rankings are independent by difficulty and prefer fewer hints, fewer mistakes, then lower time.

## Prototype caveats (to be resolved in redesign)

- Full-frame repaints cause visible terminal flickering (`scintillement`); rendering must move to buffered/differential updates.
- Keybindings and mode feedback are not intuitive or persistently visible; inline help & shortcuts around the grid are required.
- Overall terminal UI polish must be raised to high-craft quality across all supported sizes.
