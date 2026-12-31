# sudoku

A 9×9 Sudoku game, generator, and solver for the terminal and browser. Both interfaces run the same Rust engine. The browser builds it to WebAssembly and keeps play, history, themes, and rankings in local storage.

[Browser desktop](work/proofs/web-desktop.png) · [Browser mobile](work/proofs/web-mobile.png) · [Terminal with pencil marks](work/proofs/terminal-notes.png)

## Play

Run the terminal client from the source tree.

```sh
cargo run --locked -- --difficulty hard --seed 42
cargo run --locked -- --light
```

Build and serve the browser client locally. Install the Wasm target and the CLI version that matches the locked dependency first.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
make web
```

Open the URL printed by `make web`. The launcher tries `PORT=8000` and falls back to a free port. Use Settings to enter a seed, choose a variant, edit the rule set, or switch between Brume and Obsidienne. The theme editor accepts six-digit hex colors for `canvas`, `surface`, `key`, `ink`, `muted`, `accent`, `button-text`, `hairline`, `grid`, `peer`, `match`, `selected`, `region`, `error`, `error-bg`, and `hint`.

`make web-build` produces the static assets under `web/pkg/`. Serve `web/` via HTTP or HTTPS. The browser needs no application server. `make install` installs the native binary after the quality gate succeeds.

| Action | Controls |
|---|---|
| Move or select | Arrows, click, or tap. Terminal also supports `hjkl` |
| Enter digit or mark | `1`–`9` or the displayed keypad |
| Switch digits / notes | `P`, Space on the board, or right click |
| Fill legal candidates | `A` |
| Erase | `X`, Backspace, or Delete |
| Undo / redo | `U` / `Y`, or Ctrl+Z / Ctrl+Y |
| Apply a logical hint | `I` |
| New / replay / rankings | Browser buttons or terminal `N` / `R` / `S` |
| Help | `?`. Terminal `Q` quits and restores the terminal |

The terminal shows full 3×3 pencil positions where there is room. At smaller sizes it uses inline marks or a count and shows all selected-cell marks above the grid. The browser supports a touch keypad and a focusable keyboard grid.

## Rules and variants

All supported constraints and game assists have independent JSON switches. Omitted values take their classic defaults. Save a configuration to a file and pass `--rules FILE` to the CLI, or paste it into the browser's Rules JSON field. This example enables diagonals and disables answer checking against the stored solution.

```json
{
  "diagonals": true,
  "check_solution": false
}
```

| JSON key | Default | Effect when enabled |
|---|---|---|
| `rows`, `columns`, `boxes` | `true` | Digits are distinct in each active row, column, or standard 3×3 box |
| `diagonals` | `false` | Digits are distinct on both long diagonals |
| `hyper` | `false` | Four offset 3×3 regions also have distinct digits |
| `anti_knight` | `false` | Cells a knight's move apart must differ |
| `anti_king` | `false` | Cells a king's move apart must differ |
| `non_consecutive` | `false` | Orthogonally adjacent cells cannot differ by 1 |
| `regions` | `[]` | Each listed region contains 2–9 distinct cell indices from 0 to 80 in row-major order. Digits in that region must differ |
| `symmetry` | `true` | Remove clues in 180° pairs |
| `check_solution` | `true` | Also flag any entry that differs from the unique solution. Constraint conflicts are always detectable |
| `prune_notes` | `true` | Remove newly forbidden notes from peers when entering a correct digit |
| `god_mode` | `false` | Enable the undoable practice solution in the browser or with `G` in the terminal |
| `hints` | `true` | Enable explanatory logical hints |

Rules can be combined. Generation reports an error for configurations that fail to produce a playable unique grid within its search budget. For a jigsaw layout, disable `boxes` and provide nine custom regions. The printed 3×3 lines are a visual guide and region tinting follows the active variant.

Rankings keep the best ten solves per normalized rules configuration and requested difficulty, ordered by hints, errors, then time. The native client stores scores under the platform's local data directory, typically `~/.local/share/sudoku/scores.json` on Linux. Browser rankings use the current origin's storage.

## Generate, solve, and grade

```sh
cargo run --locked -- generate --difficulty expert --seed 42
cargo run --locked -- solve 530070000600195000098000060800060003400803001700020006060000280000419005000080079
cargo run --locked -- analyze 530070000600195000098000060800060003400803001700020006060000280000419005000080079
```

Input accepts digits and `.`, `_`, or `0` for blanks. Generation always verifies uniqueness and reproduces the same puzzle for the same configuration, difficulty, and 64-bit seed with this generator version. Seeds from the original prototype use a different generator.

Difficulty is a generation target. The interface displays the measured logic grade, which can differ when a seed or rule set reaches the search budget. The logical solver uses naked singles, hidden singles, locked candidates, naked pairs, X-Wing, and XY-Wing. A hint applies the next supported placement or elimination and describes its deduction. If no supported technique applies, the hint and `analyze` report the stall. The separate exact `solve` command uses MRV search.

## Quality

```sh
make check
```

The gate checks formatting, Clippy, tests, locked native and Wasm builds, JavaScript syntax, and the CLI. To reproduce the visual and interactive verification after the build on Linux, use the Chromium version supplied by Playwright and DejaVu Sans Mono for rendering the decoded terminal frames.

```sh
uvx --from playwright playwright install chromium
uv run --with playwright --with Pillow --with pyte python scripts/prove.py
```

The proof script drives a real PTY and headless Chromium and saves [captures and verification output](work/proofs/). The terminal rendering was informed by persistent controls in [Lazygit](https://github.com/jesseduffield/lazygit) and compact panels in [btop](https://github.com/aristocratos/btop). The browser research covered keypad placement, candidate legibility, and focus states. [Sudoku.com](https://sudoku.com/) · [SudokuPad / Cracking the Cryptic](https://sudokupad.com/) · [NYT Sudoku](https://www.nytimes.com/puzzles/sudoku)

## License

Business Source License 1.1. Personal, noncommercial, teaching, and academic production use is granted. The project converts to `AGPL-3.0-only` on 2030-11-05.

The browser **Controls** dialog accepts a local JSON profile for keyboard
shortcuts, gamepad buttons and signed axes, and touch direction buttons.
Use `code:KeyW` for a physical key position or `w` for its character.
The browser reports all attached keyboards as one input source.
