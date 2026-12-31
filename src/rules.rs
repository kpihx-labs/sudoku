use crate::engine::{ALL, Board};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub god_mode: bool,
    pub rows: bool,
    pub columns: bool,
    pub boxes: bool,
    pub diagonals: bool,
    pub hyper: bool,
    pub anti_knight: bool,
    pub anti_king: bool,
    pub non_consecutive: bool,
    pub regions: Vec<Vec<usize>>,
    pub symmetry: bool,
    pub check_solution: bool,
    pub prune_notes: bool,
    pub hints: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            god_mode: false,
            rows: true,
            columns: true,
            boxes: true,
            diagonals: false,
            hyper: false,
            anti_knight: false,
            anti_king: false,
            non_consecutive: false,
            regions: vec![],
            symmetry: true,
            check_solution: true,
            prune_notes: true,
            hints: true,
        }
    }
}

impl Config {
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str::<Self>(json)
            .map_err(|error| error.to_string())?
            .normalized()
    }

    pub fn normalized(mut self) -> Result<Self, String> {
        if self.regions.len() > 81 {
            return Err("Use at most 81 custom regions.".into());
        }
        for region in &mut self.regions {
            region.sort_unstable();
            region.dedup();
            if !(2..=9).contains(&region.len()) || region.iter().any(|&cell| cell >= 81) {
                return Err("Each region needs 2–9 distinct cells indexed 0–80.".into());
            }
        }
        self.regions.sort_unstable();
        self.regions.dedup();
        Ok(self)
    }

    pub fn scope(&self) -> String {
        if *self == Self::default() {
            "classic".into()
        } else {
            serde_json::to_string(self).expect("serializable rules")
        }
    }

    pub fn label(&self) -> &'static str {
        match (
            self.rows && self.columns && self.boxes,
            self.regions.is_empty(),
            self.diagonals,
            self.hyper,
            self.anti_knight,
            self.anti_king,
            self.non_consecutive,
        ) {
            (true, true, false, false, false, false, false) => "Classic",
            (true, true, true, false, false, false, false) => "Diagonal",
            (true, true, false, true, false, false, false) => "Hyper",
            (true, true, false, false, true, false, false) => "Anti-knight",
            (true, true, false, false, false, true, false) => "Anti-king",
            (true, true, false, false, false, false, true) => "Non-consecutive",
            _ => "Custom",
        }
    }
}

#[derive(Clone)]
pub(crate) struct Unit {
    pub name: String,
    pub cells: Vec<usize>,
}

pub struct Rules {
    pub(crate) units: Vec<Unit>,
    equal: [Vec<usize>; 81],
    successive: [Vec<usize>; 81],
}

pub(crate) fn line(column: bool, number: usize) -> impl Iterator<Item = usize> {
    (0..9).map(move |offset| {
        if column {
            offset * 9 + number
        } else {
            number * 9 + offset
        }
    })
}

impl Rules {
    pub fn new(config: &Config) -> Self {
        let mut units = Vec::new();
        let mut add = |name, cells| units.push(Unit { name, cells });
        for (enabled, column, label) in [
            (config.rows, false, "row"),
            (config.columns, true, "column"),
        ] {
            if enabled {
                for n in 0..9 {
                    add(format!("{label} {}", n + 1), line(column, n).collect());
                }
            }
        }
        let block = |y: usize, x: usize| (0..9).map(move |i| (y + i / 3) * 9 + x + i % 3).collect();
        if config.boxes {
            for n in 0..9 {
                add(format!("box {}", n + 1), block(n / 3 * 3, n % 3 * 3));
            }
        }
        if config.diagonals {
            add("main diagonal".into(), (0..9).map(|i| i * 10).collect());
            add(
                "other diagonal".into(),
                (0..9).map(|i| (i + 1) * 8).collect(),
            );
        }
        if config.hyper {
            for (n, (y, x)) in [(1, 1), (1, 5), (5, 1), (5, 5)].into_iter().enumerate() {
                add(format!("hyper region {}", n + 1), block(y, x));
            }
        }
        for (n, region) in config.regions.iter().enumerate() {
            add(format!("region {}", n + 1), region.clone());
        }
        let equal = std::array::from_fn(|i| {
            let mut peers = [false; 81];
            for unit in units.iter().filter(|unit| unit.cells.contains(&i)) {
                for &j in &unit.cells {
                    peers[j] = true;
                }
            }
            for (j, peer) in peers.iter_mut().enumerate() {
                let (dy, dx) = ((i / 9).abs_diff(j / 9), (i % 9).abs_diff(j % 9));
                *peer |=
                    (config.anti_knight && dx * dy == 2) || (config.anti_king && dx.max(dy) == 1);
            }
            (0..81).filter(|&j| i != j && peers[j]).collect()
        });
        let successive = std::array::from_fn(|i| {
            (0..81)
                .filter(|&j| {
                    config.non_consecutive && (i / 9).abs_diff(j / 9) + (i % 9).abs_diff(j % 9) == 1
                })
                .collect()
        });
        Self {
            units,
            equal,
            successive,
        }
    }

    pub fn peers(&self, index: usize, other: usize) -> bool {
        self.equal[index].contains(&other) || self.successive[index].contains(&other)
    }

    pub(crate) fn same_digit_peers(&self, first: usize, second: usize) -> bool {
        self.equal[first].contains(&second)
    }

    pub(crate) fn propagate(&self, masks: &mut [u16; 81], index: usize, digit: u8) {
        let bit = 1u16 << digit;
        masks[index] = 0;
        for &peer in &self.equal[index] {
            masks[peer] &= !bit;
        }
        let adjacent = (bit >> 1) | (bit << 1);
        for &peer in &self.successive[index] {
            masks[peer] &= !adjacent;
        }
    }

    pub fn candidates(&self, board: &Board, index: usize) -> u16 {
        if board[index] != 0 {
            return 0;
        }
        let equal = self.equal[index]
            .iter()
            .fold(0u16, |mask, &i| mask | (1 << board[i]));
        let consecutive = self.successive[index]
            .iter()
            .filter(|&&i| board[i] != 0)
            .fold(0u16, |mask, &i| mask | (1 << board[i]));
        ALL & !(equal | (consecutive >> 1) | (consecutive << 1))
    }

    pub fn conflict(&self, board: &Board, index: usize) -> bool {
        let digit = board[index];
        digit != 0
            && (self.equal[index].iter().any(|&i| board[i] == digit)
                || self.successive[index]
                    .iter()
                    .any(|&i| board[i] != 0 && board[i].abs_diff(digit) == 1))
    }

    pub fn valid(&self, board: &Board) -> bool {
        board
            .iter()
            .enumerate()
            .all(|(i, &v)| v <= 9 && !self.conflict(board, i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Difficulty, count_with, generate_with};

    #[test]
    fn every_variant_preset_generates_one_valid_solution() {
        for name in [
            "diagonals",
            "hyper",
            "anti_knight",
            "anti_king",
            "non_consecutive",
        ] {
            let config = Config::from_json(&format!(r#"{{"{name}":true}}"#)).unwrap();
            let rules = Rules::new(&config);
            let puzzle = generate_with(Difficulty::Medium, 42, &config).unwrap();
            assert!(rules.valid(&puzzle.solution), "{name}");
            assert_eq!(count_with(&mut { puzzle.puzzle }, 2, &rules), 1, "{name}");
        }
    }

    #[test]
    fn duplicate_constraints_normalize_and_disabled_constraints_leave_candidates_free() {
        let config = Config::from_json(
            r#"{"rows":false,"columns":false,"boxes":false,"regions":[[10,0],[0,10]]}"#,
        )
        .unwrap();
        assert_eq!(config.regions, vec![vec![0, 10]]);
        let rules = Rules::new(&config);
        let mut board = [0; 81];
        board[0] = 4;
        assert_eq!(rules.candidates(&board, 10), ALL & !(1 << 4));
        assert_eq!(rules.candidates(&board, 1), ALL);
        assert!(generate_with(Difficulty::Easy, 42, &config).is_err());
    }
}
