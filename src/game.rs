use crate::{
    engine::{Board, Difficulty, Puzzle, generate_with},
    logic::{Analysis, Logic},
    rules::{Config, Rules},
};
use serde::{Deserialize, Serialize};
use serde_big_array::BigArray;
use std::time::Duration;
use web_time::Instant;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Position {
    #[serde(with = "BigArray")]
    values: Board,
    #[serde(with = "BigArray")]
    notes: [u16; 81],
    #[serde(with = "BigArray")]
    eliminated: [u16; 81],
}

#[derive(Clone, Serialize, Deserialize)]
struct Move {
    position: Position,
    cursor: usize,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Highlight {
    Normal,
    Peer,
    Match,
    Selected,
}

#[derive(Serialize)]
pub struct Cell {
    pub value: u8,
    pub given: bool,
    pub notes: u16,
    pub highlight: Highlight,
    pub conflict: bool,
    pub focus: bool,
    pub region: bool,
}

pub struct Game {
    position: Position,
    puzzle: Puzzle,
    pub config: Config,
    rules: Rules,
    pub cursor: usize,
    pub pencil: bool,
    pub mistakes: u32,
    pub hints: u32,
    pub status: String,
    focus: Vec<usize>,
    undo: Vec<Move>,
    redo: Vec<Move>,
    accumulated: Duration,
    started: Instant,
    finished: Option<Duration>,
    recorded: bool,
}

impl Game {
    pub fn new(difficulty: Difficulty, seed: u64, config: Config) -> Result<Self, String> {
        let config = config.normalized()?;
        let puzzle = generate_with(difficulty, seed, &config)?;
        Ok(Self::from_puzzle(puzzle, config))
    }

    fn from_puzzle(puzzle: Puzzle, config: Config) -> Self {
        Self {
            position: Position {
                values: puzzle.puzzle,
                notes: [0; 81],
                eliminated: [0; 81],
            },
            cursor: puzzle
                .puzzle
                .iter()
                .position(|&value| value == 0)
                .unwrap_or(0),
            rules: Rules::new(&config),
            config,
            puzzle,
            pencil: false,
            mistakes: 0,
            hints: 0,
            status: String::new(),
            focus: vec![],
            undo: vec![],
            redo: vec![],
            accumulated: Duration::ZERO,
            started: Instant::now(),
            finished: None,
            recorded: false,
        }
    }

    pub fn restart(&mut self) {
        *self = Self::from_puzzle(self.puzzle.clone(), self.config.clone());
    }

    pub fn seed(&self) -> u64 {
        self.puzzle.seed
    }
    pub fn difficulty(&self) -> Difficulty {
        self.puzzle.difficulty
    }
    pub fn analysis(&self) -> &Analysis {
        &self.puzzle.analysis
    }
    pub fn won(&self) -> bool {
        self.finished.is_some()
    }
    pub fn recorded(&self) -> bool {
        self.recorded
    }
    pub fn mark_recorded(&mut self) {
        self.recorded = true;
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn filled(&self) -> usize {
        self.position
            .values
            .iter()
            .filter(|&&value| value != 0)
            .count()
    }

    pub fn elapsed(&self) -> Duration {
        self.finished
            .unwrap_or_else(|| self.accumulated + self.started.elapsed())
    }

    pub fn select(&mut self, index: usize) {
        if index < 81 {
            self.cursor = index;
        }
    }

    pub fn move_cursor(&mut self, dx: isize, dy: isize) {
        let x = (self.cursor % 9).saturating_add_signed(dx).min(8);
        let y = (self.cursor / 9).saturating_add_signed(dy).min(8);
        self.select(y * 9 + x);
    }

    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        let selected = self.position.values[self.cursor];
        (0..81).map(move |index| {
            let value = self.position.values[index];
            let given = self.puzzle.puzzle[index] != 0;
            let (y, x) = (index / 9, index % 9);
            Cell {
                value,
                given,
                notes: self.position.notes[index],
                highlight: if self.cursor == index {
                    Highlight::Selected
                } else if selected != 0 && value == selected {
                    Highlight::Match
                } else if self.rules.peers(self.cursor, index) {
                    Highlight::Peer
                } else {
                    Highlight::Normal
                },
                conflict: self.rules.conflict(&self.position.values, index)
                    || (self.config.check_solution
                        && value != 0
                        && value != self.puzzle.solution[index]),
                focus: self.focus.contains(&index),
                region: (self.config.diagonals && (x == y || x + y == 8))
                    || (self.config.hyper
                        && [1..=3, 5..=7].iter().any(|r| r.contains(&x))
                        && [1..=3, 5..=7].iter().any(|r| r.contains(&y)))
                    || self.config.regions.iter().any(|r| r.contains(&index)),
            }
        })
    }

    pub fn set(&mut self, value: u8) {
        if self.won() || self.puzzle.puzzle[self.cursor] != 0 || !(1..=9).contains(&value) {
            return;
        }
        let current = self.position.values[self.cursor];
        if self.pencil {
            if current != 0 {
                return;
            }
            self.remember();
            self.position.notes[self.cursor] ^= 1 << value;
        } else if current != value {
            self.remember();
            self.place(self.cursor, value);
            if if self.config.check_solution {
                value != self.puzzle.solution[self.cursor]
            } else {
                self.rules.conflict(&self.position.values, self.cursor)
            } {
                self.mistakes += 1;
            }
            self.check_win();
        }
    }

    pub fn erase(&mut self) {
        let index = self.cursor;
        if self.won()
            || self.puzzle.puzzle[index] != 0
            || (self.position.values[index] == 0 && self.position.notes[index] == 0)
        {
            return;
        }
        self.remember();
        if self.position.values[index] != 0 {
            self.position.eliminated.fill(0);
        }
        self.position.values[index] = 0;
        self.position.notes[index] = 0;
    }

    pub fn undo(&mut self) {
        if let Some(change) = self.undo.pop() {
            self.redo.push(self.snapshot());
            self.restore(change);
        }
    }

    pub fn redo(&mut self) {
        if let Some(change) = self.redo.pop() {
            self.undo.push(self.snapshot());
            self.restore(change);
        }
    }

    pub fn reveal_solution(&mut self) {
        if self.won() || !self.config.god_mode {
            return;
        }
        self.remember();
        self.position.values = self.puzzle.solution;
        self.position.notes.fill(0);
        self.position.eliminated.fill(0);
        self.hints += 1;
        self.status = "Practice solution revealed.".into();
        self.check_win();
    }

    pub fn hint(&mut self) {
        if self.won() {
            return;
        }
        self.clear_status();
        if !self.config.hints {
            self.status = "Hints are disabled by these rules.".into();
            return;
        }
        let board = &self.position.values;
        if board
            .iter()
            .zip(self.puzzle.solution)
            .any(|(&value, expected)| value != 0 && value != expected)
        {
            self.status = "Review your entries before asking for a logical deduction.".into();
            return;
        }
        let mut logic = Logic::new(board, &self.rules);
        logic.exclude(&self.position.eliminated);
        let Some(step) = logic.next() else {
            self.status = "The available techniques found no further deduction.".into();
            return;
        };
        self.remember();
        self.hints += 1;
        if let Some((index, digit)) = step.place {
            self.select(index);
            self.place(index, digit);
        }
        if !step.remove.is_empty() {
            self.select(step.remove[0].0);
            for (index, mask) in step.remove {
                let allowed = self.rules.candidates(&self.position.values, index);
                self.position.eliminated[index] |= mask;
                self.position.notes[index] = allowed & !self.position.eliminated[index];
            }
        }
        self.status = format!("{} · {}", step.technique.name(), step.explanation);
        self.focus = step.focus;
        self.check_win();
    }

    pub fn auto_notes(&mut self) {
        if self.won() {
            return;
        }
        let notes = std::array::from_fn(|i| {
            self.rules.candidates(&self.position.values, i) & !self.position.eliminated[i]
        });
        if notes != self.position.notes {
            self.remember();
            self.position.notes = notes;
        }
    }

    fn place(&mut self, index: usize, digit: u8) {
        if self.position.values[index] != 0 {
            self.position.eliminated.fill(0);
        }
        self.position.values[index] = digit;
        self.position.notes[index] = 0;
        if self.config.prune_notes && digit == self.puzzle.solution[index] {
            self.rules.propagate(&mut self.position.notes, index, digit);
        }
    }

    fn clear_status(&mut self) {
        self.status.clear();
        self.focus.clear();
    }

    fn snapshot(&self) -> Move {
        Move {
            position: self.position.clone(),
            cursor: self.cursor,
        }
    }

    fn remember(&mut self) {
        self.undo.push(self.snapshot());
        self.redo.clear();
        self.clear_status();
    }

    fn restore(&mut self, change: Move) {
        self.position = change.position;
        self.cursor = change.cursor;
        self.clear_status();
        if let Some(elapsed) = self.finished.take() {
            self.accumulated = elapsed;
            self.started = Instant::now();
        }
        self.check_win();
    }

    fn check_win(&mut self) {
        if self.position.values == self.puzzle.solution {
            self.finished = Some(self.elapsed());
        }
    }

    pub fn save(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&Save {
            version: 1,
            seed: self.seed().to_string(),
            difficulty: self.difficulty(),
            config: self.config.clone(),
            current: self.snapshot(),
            undo: self.undo.clone(),
            redo: self.redo.clone(),
            pencil: self.pencil,
            mistakes: self.mistakes,
            hints: self.hints,
            milliseconds: self.elapsed().as_millis() as u64,
            recorded: self.recorded,
            status: self.status.clone(),
            focus: self.focus.clone(),
        })
    }

    pub fn load(json: &str) -> Result<Self, String> {
        let save: Save = serde_json::from_str(json).map_err(|error| error.to_string())?;
        if save.version != 1 {
            return Err("Unsupported save version.".into());
        }
        let seed = save.seed.parse().map_err(|_| "Invalid saved seed.")?;
        let mut game = Self::new(save.difficulty, seed, save.config)?;
        let valid = |state: &Move| {
            state.cursor < 81
                && state
                    .position
                    .values
                    .iter()
                    .zip(game.puzzle.puzzle)
                    .all(|(&value, given)| value <= 9 && (given == 0 || given == value))
                && state
                    .position
                    .notes
                    .iter()
                    .chain(&state.position.eliminated)
                    .all(|mask| mask & !crate::engine::ALL == 0)
        };
        if !valid(&save.current)
            || !save.undo.iter().chain(&save.redo).all(valid)
            || save.focus.iter().any(|&i| i >= 81)
        {
            return Err("The save contains invalid cells or notes.".into());
        }
        game.accumulated = Duration::from_millis(save.milliseconds);
        game.started = Instant::now();
        game.restore(save.current);
        game.undo = save.undo;
        game.redo = save.redo;
        game.pencil = save.pencil;
        game.mistakes = save.mistakes;
        game.hints = save.hints;
        game.recorded = save.recorded;
        game.status = save.status;
        game.focus = save.focus;
        Ok(game)
    }
}

#[derive(Serialize, Deserialize)]
struct Save {
    version: u8,
    seed: String,
    difficulty: Difficulty,
    config: Config,
    current: Move,
    undo: Vec<Move>,
    redo: Vec<Move>,
    pencil: bool,
    mistakes: u32,
    hints: u32,
    milliseconds: u64,
    recorded: bool,
    status: String,
    focus: Vec<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_restores_peer_notes_and_survives_reload() {
        let mut game = Game::new(Difficulty::Easy, 42, Config::default()).unwrap();
        game.auto_notes();
        let initial = game.position.clone();
        let value = game.puzzle.solution[game.cursor];
        game.set(value);
        let moved = game.position.clone();
        game.undo();
        assert!(game.position == initial);
        let mut restored = Game::load(&game.save().unwrap()).unwrap();
        restored.redo();
        assert!(restored.position == moved);
        restored.undo();
        restored.erase();
        assert!(!restored.can_redo());
    }

    #[test]
    fn hints_apply_real_deductions_and_undo_without_refunding_assistance() {
        let mut game = Game::new(Difficulty::Easy, 42, Config::default()).unwrap();
        let before = game.filled();
        game.hint();
        assert_eq!(game.filled(), before + 1);
        assert!(game.status.contains("Naked single"));
        game.undo();
        assert_eq!(game.filled(), before);
        assert_eq!(game.hints, 1);
    }
}
