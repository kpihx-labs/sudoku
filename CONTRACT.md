# Runtime contract

## Engine

- Seed, requested difficulty, and normalized rules determine one grid for the current generator version in both clients.
- The generator verifies uniqueness after each accepted clue removal. By default, removal is 180° symmetric.
- Exact search uses minimum remaining values and candidate bitmasks, caps solution counting at the requested limit, and restores the input after counting.
- Generation is bounded. An unsuccessful search returns an error. Logic grade is measured independently of the requested generation difficulty.
- JSON switches control each built-in constraint. Custom regions are all-different units with 2–9 cells.

## Game

- Givens are immutable. Entries remain in the grid and conflicting entries are highlighted under the active rules. Answer checking is configurable.
- Auto-notes reflect legal candidates and proven eliminations. Optional peer pruning follows the active constraints.
- Undo and redo restore the full board and candidate state, including edits to peers. A new edit discards redo. Elapsed time, hints used, and errors are cumulative.
- A logical hint names its technique and applies one deduction. If the current board is inconsistent or the supported techniques stall, the player receives a status message.
- Completion freezes elapsed time and leaves the solved board visible. Undo can resume a completed puzzle without recording the same solve twice.

## Interfaces and persistence

- Both clients use the Rust game state and the same highlight classifications.
- The terminal updates changed screen cells and keeps keyboard operation available. Raw mode, alternate screen, cursor, and mouse capture are restored on exit.
- The browser stores game state, history, theme, and rankings locally.
- Rankings are scoped by normalized rules and requested difficulty and prefer fewer hints, then fewer errors, then a lower time.
