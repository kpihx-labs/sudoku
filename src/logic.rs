use crate::{
    engine::{Board, Difficulty, digits},
    rules::{Rules, line},
};
use serde::Serialize;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Technique {
    NakedSingle,
    HiddenSingle,
    LockedCandidates,
    NakedPair,
    XWing,
    XYWing,
}

impl Technique {
    pub fn name(self) -> &'static str {
        match self {
            Self::NakedSingle => "Naked single",
            Self::HiddenSingle => "Hidden single",
            Self::LockedCandidates => "Locked candidates",
            Self::NakedPair => "Naked pair",
            Self::XWing => "X-Wing",
            Self::XYWing => "XY-Wing",
        }
    }

    fn grade(self) -> Difficulty {
        match self {
            Self::NakedSingle => Difficulty::Easy,
            Self::HiddenSingle => Difficulty::Medium,
            Self::LockedCandidates | Self::NakedPair => Difficulty::Hard,
            Self::XWing | Self::XYWing => Difficulty::Expert,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Step {
    pub technique: Technique,
    pub explanation: String,
    pub focus: Vec<usize>,
    pub place: Option<(usize, u8)>,
    pub remove: Vec<(usize, u16)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Analysis {
    pub grade: Difficulty,
    pub solved: bool,
    pub steps: usize,
    pub hardest: &'static str,
}

pub(crate) fn coordinate(index: usize) -> String {
    format!("R{}C{}", index / 9 + 1, index % 9 + 1)
}

pub fn analyze(board: &Board, rules: &Rules) -> Analysis {
    let mut state = Logic::new(board, rules);
    let mut result = Analysis {
        grade: Difficulty::Easy,
        solved: false,
        steps: 0,
        hardest: "None",
    };
    if !rules.valid(board) {
        return result;
    }
    while let Some(step) = state.next() {
        let grade = step.technique.grade();
        if result.steps == 0 || grade >= result.grade {
            result.grade = grade;
            result.hardest = step.technique.name();
        }
        result.steps += 1;
        state.apply(&step);
    }
    result.solved = !state.board.contains(&0);
    result
}

pub struct Logic<'a> {
    board: Board,
    masks: [u16; 81],
    rules: &'a Rules,
}

impl<'a> Logic<'a> {
    pub fn new(board: &Board, rules: &'a Rules) -> Self {
        Self {
            board: *board,
            masks: std::array::from_fn(|i| rules.candidates(board, i)),
            rules,
        }
    }

    pub(crate) fn exclude(&mut self, eliminated: &[u16; 81]) {
        for (mask, impossible) in self.masks.iter_mut().zip(eliminated) {
            *mask &= !impossible;
        }
    }

    pub fn apply(&mut self, step: &Step) {
        if let Some((index, digit)) = step.place {
            self.board[index] = digit;
            self.rules.propagate(&mut self.masks, index, digit);
        }
        for &(index, mask) in &step.remove {
            self.masks[index] &= !mask;
        }
    }

    pub fn next(&self) -> Option<Step> {
        if self
            .board
            .iter()
            .zip(self.masks)
            .any(|(&value, mask)| value == 0 && mask == 0)
        {
            return None;
        }
        self.naked_single()
            .or_else(|| self.hidden_single())
            .or_else(|| self.locked())
            .or_else(|| self.pair())
            .or_else(|| self.x_wing())
            .or_else(|| self.xy_wing())
    }

    fn naked_single(&self) -> Option<Step> {
        let index = self.masks.iter().position(|mask| mask.count_ones() == 1)?;
        let digit = self.masks[index].trailing_zeros() as u8;
        Some(Step {
            technique: Technique::NakedSingle,
            explanation: format!(
                "{} can only take {} under the active rules.",
                coordinate(index),
                digit
            ),
            focus: vec![index],
            place: Some((index, digit)),
            remove: vec![],
        })
    }

    fn positions(&self, cells: impl IntoIterator<Item = usize>, digit: u8) -> Vec<usize> {
        cells
            .into_iter()
            .filter(|&i| self.masks[i] & (1 << digit) != 0)
            .collect()
    }

    fn hidden_single(&self) -> Option<Step> {
        for unit in self.rules.units.iter().filter(|unit| unit.cells.len() == 9) {
            for digit in 1..=9 {
                let cells = self.positions(unit.cells.iter().copied(), digit);
                if let [index] = cells[..] {
                    return Some(Step {
                        technique: Technique::HiddenSingle,
                        explanation: format!(
                            "{} is the only cell that can take {} in {}.",
                            coordinate(index),
                            digit,
                            unit.name
                        ),
                        focus: cells,
                        place: Some((index, digit)),
                        remove: vec![],
                    });
                }
            }
        }
        None
    }

    fn locked(&self) -> Option<Step> {
        for base in self.rules.units.iter().filter(|unit| unit.cells.len() == 9) {
            for digit in 1..=9 {
                let cells = self.positions(base.cells.iter().copied(), digit);
                if cells.len() < 2 {
                    continue;
                }
                for cover in &self.rules.units {
                    if !cells.iter().all(|i| cover.cells.contains(i)) {
                        continue;
                    }
                    let remove: Vec<_> = self
                        .positions(cover.cells.iter().copied(), digit)
                        .into_iter()
                        .filter(|i| !base.cells.contains(i))
                        .map(|i| (i, 1 << digit))
                        .collect();
                    if !remove.is_empty() {
                        return Some(Step {
                            technique: Technique::LockedCandidates,
                            explanation: format!(
                                "All positions for {} in {} lie in {}. Remove {} from the other cells in {}.",
                                digit, base.name, cover.name, digit, cover.name
                            ),
                            focus: cells,
                            place: None,
                            remove,
                        });
                    }
                }
            }
        }
        None
    }

    fn pair(&self) -> Option<Step> {
        for unit in &self.rules.units {
            for (offset, &first) in unit.cells.iter().enumerate() {
                let mask = self.masks[first];
                if mask.count_ones() != 2 {
                    continue;
                }
                for &second in &unit.cells[offset + 1..] {
                    if self.masks[second] != mask {
                        continue;
                    }
                    let remove: Vec<_> = unit
                        .cells
                        .iter()
                        .copied()
                        .filter(|&i| i != first && i != second && self.masks[i] & mask != 0)
                        .map(|i| (i, self.masks[i] & mask))
                        .collect();
                    if !remove.is_empty() {
                        let pair: Vec<_> = digits(mask).collect();
                        return Some(Step {
                            technique: Technique::NakedPair,
                            explanation: format!(
                                "{} and {} must take {} and {} in some order. Remove both digits elsewhere in {}.",
                                coordinate(first),
                                coordinate(second),
                                pair[0],
                                pair[1],
                                unit.name
                            ),
                            focus: vec![first, second],
                            place: None,
                            remove,
                        });
                    }
                }
            }
        }
        None
    }

    fn x_wing(&self) -> Option<Step> {
        if !["row 1", "column 1"]
            .iter()
            .all(|name| self.rules.units.iter().any(|unit| unit.name == *name))
        {
            return None;
        }
        for column in [false, true] {
            for digit in 1..=9 {
                let positions: [_; 9] =
                    std::array::from_fn(|n| self.positions(line(column, n), digit));
                let cross = |i| if column { i / 9 } else { i % 9 };
                for first in 0..9 {
                    let [a, b] = positions[first][..] else {
                        continue;
                    };
                    for (second, candidates) in positions.iter().enumerate().skip(first + 1) {
                        let [c, d] = candidates[..] else {
                            continue;
                        };
                        if (cross(a), cross(b)) != (cross(c), cross(d)) {
                            continue;
                        }
                        let focus = vec![a, b, c, d];
                        let remove: Vec<_> = [cross(a), cross(b)]
                            .into_iter()
                            .flat_map(|n| line(!column, n))
                            .filter(|i| !focus.contains(i) && self.masks[*i] & (1 << digit) != 0)
                            .map(|i| (i, 1 << digit))
                            .collect();
                        if !remove.is_empty() {
                            let (base, cover) = if column {
                                ("columns", "rows")
                            } else {
                                ("rows", "columns")
                            };
                            return Some(Step {
                                technique: Technique::XWing,
                                explanation: format!(
                                    "{} appears in the same two {} across {} {} and {}. Remove {} elsewhere in those {}.",
                                    digit,
                                    cover,
                                    base,
                                    first + 1,
                                    second + 1,
                                    digit,
                                    cover
                                ),
                                focus,
                                place: None,
                                remove,
                            });
                        }
                    }
                }
            }
        }
        None
    }
    fn xy_wing(&self) -> Option<Step> {
        let pairs: Vec<_> = (0..81)
            .filter(|&i| self.masks[i].count_ones() == 2)
            .collect();
        for &pivot in &pairs {
            let center = self.masks[pivot];
            let wings: Vec<_> = pairs
                .iter()
                .copied()
                .filter(|&i| {
                    self.rules.same_digit_peers(pivot, i)
                        && (self.masks[i] & center).count_ones() == 1
                })
                .collect();
            for (offset, &first) in wings.iter().enumerate() {
                for &second in &wings[offset + 1..] {
                    let (left, right) = (self.masks[first], self.masks[second]);
                    let bit = left & right & !center;
                    if bit == 0 || (left | right) & center != center {
                        continue;
                    }
                    let remove: Vec<_> = (0..81)
                        .filter(|&i| {
                            self.masks[i] & bit != 0
                                && self.rules.same_digit_peers(first, i)
                                && self.rules.same_digit_peers(second, i)
                        })
                        .map(|i| (i, bit))
                        .collect();
                    if !remove.is_empty() {
                        let digit = bit.trailing_zeros();
                        return Some(Step {
                            technique: Technique::XYWing,
                            explanation: format!(
                                "Whichever digit goes in {}, either {} or {} must take {}. Remove {} from cells that see both wings.",
                                coordinate(pivot),
                                coordinate(first),
                                coordinate(second),
                                digit,
                                digit
                            ),
                            focus: vec![pivot, first, second],
                            place: None,
                            remove,
                        });
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engine::{parse, solve_with},
        rules::Config,
    };

    #[test]
    fn advanced_traces_place_and_eliminate_only_proven_digits() {
        let rules = Rules::new(&Config::default());
        for (text, technique) in [
            (
                "2...5..6.7.....54.3..6.7...6...21.3...2...4...8.74...1...4.9..5.39.....7.7..3...4",
                Technique::XYWing,
            ),
            (
                ".8..4...3...6.1..2.5.8..14..17..4.9...9...2...2.9..43..48..6.2.9..3.8...1...9..5.",
                Technique::XWing,
            ),
        ] {
            let board = parse(text).unwrap();
            let mut answer = board;
            assert!(solve_with(&mut answer, &rules));
            let mut trace = Logic::new(&board, &rules);
            let mut observed = false;
            while let Some(step) = trace.next() {
                observed |= step.technique == technique;
                if let Some((index, digit)) = step.place {
                    assert_eq!(digit, answer[index], "{}", step.explanation);
                }
                for &(index, mask) in &step.remove {
                    assert_eq!(mask & (1 << answer[index]), 0, "{}", step.explanation);
                }
                trace.apply(&step);
            }
            assert!(observed);
            assert_eq!(trace.board, answer);
        }
    }
}
