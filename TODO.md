# TODO

The native and browser redesign is implemented. Both clients use the same Rust engine and expose the same puzzles, logical deductions, and score ordering. The repository includes reproducible PTY and Chromium interaction tests and their captures in [work/proofs](work/proofs/).

## Follow-up

- Expand the logical solver with additional techniques and broaden the corpus of graded puzzles for custom variants.
- Distinguish overlapping custom regions visually, including an alternate treatment for monochrome terminals.
- Add interactive import and export of authored grids. The CLI already accepts grids for solving and analysis.
- Repeat the responsive and terminal checks on physical touch devices and a wider range of terminal emulators.
