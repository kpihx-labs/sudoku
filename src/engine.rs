use crate::{
    logic::{Analysis, analyze},
    rules::{Config, Rules},
};
use rand_chacha::ChaCha8Rng;
use rand_core::{RngCore, SeedableRng};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

pub type Board = [u8; 81];
pub(crate) const ALL: u16 = 0b11_1111_1110;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    Expert,
}

impl Difficulty {
    pub fn clues(self) -> usize {
        match self {
            Self::Easy => 42,
            Self::Medium => 34,
            Self::Hard => 28,
            Self::Expert => 22,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
            Self::Expert => "expert",
        }
    }
}

impl FromStr for Difficulty {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "easy" => Ok(Self::Easy),
            "medium" => Ok(Self::Medium),
            "hard" => Ok(Self::Hard),
            "expert" => Ok(Self::Expert),
            _ => Err("difficulty must be easy, medium, hard, or expert".into()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Puzzle {
    pub puzzle: Board,
    pub solution: Board,
    pub difficulty: Difficulty,
    pub seed: u64,
    pub analysis: Analysis,
}

pub fn generate(difficulty: Difficulty, seed: Option<u64>) -> Puzzle {
    let seed = seed.unwrap_or_else(random_seed);
    generate_with(difficulty, seed, &Config::default()).expect("classic Sudoku can be generated")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn random_seed() -> u64 {
    rand::random()
}

#[cfg(target_arch = "wasm32")]
fn random_seed() -> u64 {
    panic!("browser generation requires an explicit seed")
}

pub fn generate_with(difficulty: Difficulty, seed: u64, config: &Config) -> Result<Puzzle, String> {
    let config = config.clone().normalized()?;
    let rules = Rules::new(&config);
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut best = None::<(Puzzle, (u8, usize))>;
    // A deterministic node budget bounds pathological combinations of constraints.
    let attempts = match difficulty {
        Difficulty::Easy => 4,
        Difficulty::Medium => 10,
        Difficulty::Hard => 24,
        Difficulty::Expert => 64,
    };
    for _ in 0..attempts {
        let solution = match full_grid(&rules, &config, &mut rng) {
            Ok(solution) => solution,
            Err(_) if best.is_some() => break,
            Err(error) => return Err(error),
        };
        let mut puzzle = solution;
        let mut positions: Vec<_> = (0..if config.symmetry { 41 } else { 81 }).collect();
        shuffle(&mut positions, &mut rng);
        let mut clues = 81;
        for index in positions {
            let mirror = if config.symmetry { 80 - index } else { index };
            let taken = if index == mirror { 1 } else { 2 };
            if clues - taken < difficulty.clues() {
                continue;
            }
            puzzle[index] = 0;
            puzzle[mirror] = 0;
            if search(&mut puzzle, &rules, 2, &mut None, &mut 40_000)
                .is_ok_and(|(count, _)| count == 1)
            {
                clues -= taken;
            } else {
                puzzle[index] = solution[index];
                puzzle[mirror] = solution[mirror];
            }
        }
        if clues == 81 {
            continue;
        }
        let analysis = analyze(&puzzle, &rules);
        let grade = analysis.grade as u8;
        let distance = grade.abs_diff(difficulty as u8) + u8::from(!analysis.solved) * 4;
        let rank = (distance, clues);
        let candidate = Puzzle {
            puzzle,
            solution,
            difficulty,
            seed,
            analysis,
        };
        if distance == 0 {
            return Ok(candidate);
        }
        if best.as_ref().is_none_or(|(_, previous)| rank < *previous) {
            best = Some((candidate, rank));
        }
    }
    best.map(|(puzzle, _)| puzzle).ok_or_else(|| {
        "No playable unique grid was found with these rules. Enable more constraints.".into()
    })
}

pub fn solve(board: &mut Board) -> bool {
    solve_with(board, &Rules::new(&Config::default()))
}

pub fn solve_with(board: &mut Board, rules: &Rules) -> bool {
    if !rules.valid(board) {
        return false;
    }
    let mut budget = usize::MAX;
    match search(board, rules, 1, &mut None, &mut budget) {
        Ok((1, Some(solution))) => {
            *board = solution;
            true
        }
        _ => false,
    }
}

pub fn count_solutions(board: &mut Board, limit: usize) -> usize {
    count_with(board, limit, &Rules::new(&Config::default()))
}

pub fn count_with(board: &mut Board, limit: usize, rules: &Rules) -> usize {
    if limit == 0 || !rules.valid(board) {
        return 0;
    }
    let mut budget = usize::MAX;
    search(board, rules, limit, &mut None, &mut budget)
        .expect("search budget")
        .0
}

fn full_grid(rules: &Rules, config: &Config, rng: &mut ChaCha8Rng) -> Result<Board, String> {
    if config.non_consecutive {
        // A cyclic Latin construction supplies a starting grid for this particularly
        // restrictive preset. Dihedral transforms and digit reversal preserve it.
        let shifts = [0, 3, 6, 7, 1, 4, 5, 8, 2];
        let cycle = [1, 3, 5, 7, 9, 2, 4, 6, 8];
        let transform = rng.next_u32();
        let grid = std::array::from_fn(|i| {
            let (mut y, mut x) = (i / 9, i % 9);
            if transform & 1 != 0 {
                (y, x) = (x, y);
            }
            if transform & 2 != 0 {
                y = 8 - y;
            }
            if transform & 4 != 0 {
                x = 8 - x;
            }
            let digit = cycle[(shifts[y] + x + (transform >> 4) as usize % 9) % 9];
            if transform & 8 == 0 {
                digit
            } else {
                10 - digit
            }
        });
        if rules.valid(&grid) {
            return Ok(grid);
        }
    }

    for _ in 0..3 {
        match search(&mut [0; 81], rules, 1, &mut Some(rng), &mut 100_000) {
            Ok((_, Some(solution))) => return Ok(solution),
            Ok((_, None)) => return Err("These constraints have no complete grid.".into()),
            Err(_) => {}
        }
    }
    Err("Generation search limit reached for these constraints.".into())
}

fn search(
    board: &mut Board,
    rules: &Rules,
    limit: usize,
    random: &mut Option<&mut ChaCha8Rng>,
    budget: &mut usize,
) -> Result<(usize, Option<Board>), String> {
    let masks = std::array::from_fn(|index| rules.candidates(board, index));
    search_masks(board, masks, rules, limit, random, budget)
}

fn search_masks(
    board: &mut Board,
    masks: [u16; 81],
    rules: &Rules,
    limit: usize,
    random: &mut Option<&mut ChaCha8Rng>,
    budget: &mut usize,
) -> Result<(usize, Option<Board>), String> {
    if *budget == 0 {
        return Err("Generation search limit reached for these constraints.".into());
    }
    *budget -= 1;
    let mut next = None;
    let mut smallest = 10;
    for (index, &value) in board.iter().enumerate() {
        if value != 0 {
            continue;
        }
        let mask = masks[index];
        if mask == 0 {
            return Ok((0, None));
        }
        let size = mask.count_ones();
        if size < smallest {
            next = Some((index, mask));
            smallest = size;
            if size == 1 {
                break;
            }
        }
    }
    let Some((index, mask)) = next else {
        return Ok((1, Some(*board)));
    };
    let mut order = [0; 9];
    let len = mask.count_ones() as usize;
    for (slot, value) in order.iter_mut().zip(digits(mask)) {
        *slot = value;
    }
    if let Some(rng) = random {
        shuffle(&mut order[..len], rng);
    }
    let mut found = 0;
    let mut solution = None;
    for &value in &order[..len] {
        board[index] = value;
        let mut next_masks = masks;
        rules.propagate(&mut next_masks, index, value);
        let result = search_masks(board, next_masks, rules, limit - found, random, budget);
        board[index] = 0;
        let (count, candidate) = result?;
        found += count;
        solution = solution.or(candidate);
        if found == limit {
            break;
        }
    }
    Ok((found, solution))
}

fn shuffle<T>(values: &mut [T], rng: &mut ChaCha8Rng) {
    for index in (1..values.len()).rev() {
        let range = (index + 1) as u32;
        // Rejection sampling keeps the sequence portable across 32- and 64-bit targets.
        let cutoff = u32::MAX - u32::MAX % range;
        let mut value = rng.next_u32();
        while value >= cutoff {
            value = rng.next_u32();
        }
        values.swap(index, (value % range) as usize);
    }
}

pub(crate) fn digits(mask: u16) -> impl Iterator<Item = u8> {
    (1..=9).filter(move |value| mask & (1 << value) != 0)
}

pub fn parse(text: &str) -> Result<Board, String> {
    parse_with(text, &Rules::new(&Config::default()))
}

pub fn parse_with(text: &str, rules: &Rules) -> Result<Board, String> {
    let cells: Vec<_> = text
        .chars()
        .filter(|character| !character.is_whitespace() && *character != '|')
        .collect();
    if cells.len() != 81 {
        return Err("puzzle must contain exactly 81 cells".into());
    }
    let mut board = [0; 81];
    for (index, character) in cells.into_iter().enumerate() {
        board[index] = match character {
            '.' | '_' | '0' => 0,
            '1'..='9' => character as u8 - b'0',
            _ => return Err(format!("invalid puzzle character: {character}")),
        };
    }
    if !rules.valid(&board) {
        return Err("puzzle contains conflicting givens".into());
    }
    Ok(board)
}

pub fn encode(board: &Board) -> String {
    board
        .iter()
        .map(|value| {
            if *value == 0 {
                '.'
            } else {
                char::from(b'0' + *value)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUZZLE: &str =
        "530070000600195000098000060800060003400803001700020006060000280000419005000080079";

    #[test]
    fn solves_known_puzzle() {
        let mut board = parse(PUZZLE).expect("valid puzzle");
        assert!(solve(&mut board));
        assert!(board.iter().all(|&v| v != 0) && Rules::new(&Config::default()).valid(&board));
    }

    #[test]
    fn generated_puzzle_is_unique_and_symmetric() {
        let generated = generate(Difficulty::Medium, Some(42));
        let mut puzzle = generated.puzzle;
        assert_eq!(count_solutions(&mut puzzle, 2), 1);
        for index in 0..81 {
            assert_eq!(
                generated.puzzle[index] == 0,
                generated.puzzle[80 - index] == 0
            );
        }
    }

    #[test]
    fn deterministic_seed_reproduces_puzzle() {
        assert_eq!(
            generate(Difficulty::Hard, Some(7)).puzzle,
            generate(Difficulty::Hard, Some(7)).puzzle
        );
    }

    #[test]
    fn rejects_conflicting_givens() {
        let mut invalid = PUZZLE.to_string();
        invalid.replace_range(1..2, "5");
        assert!(parse(&invalid).is_err());
    }
}
