use crate::{engine::Difficulty, game::Game};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    pub difficulty: String,
    #[serde(default = "classic")]
    pub scope: String,
    pub milliseconds: u64,
    pub mistakes: u32,
    pub hints: u32,
    pub date: String,
}

fn classic() -> String {
    "classic".into()
}

impl Score {
    pub fn from_game(game: &Game, date: String) -> Self {
        Self {
            difficulty: game.difficulty().name().into(),
            scope: game.config.scope(),
            milliseconds: game.elapsed().as_millis() as u64,
            mistakes: game.mistakes,
            hints: game.hints,
            date,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Scores {
    pub entries: Vec<Score>,
}

impl Scores {
    pub fn insert(&mut self, score: Score) {
        let (scope, difficulty) = (score.scope.clone(), score.difficulty.clone());
        self.entries.push(score);
        self.entries
            .sort_by_key(|entry| (entry.hints, entry.mistakes, entry.milliseconds));
        let mut count = 0;
        self.entries.retain(|entry| {
            if entry.scope != scope || entry.difficulty != difficulty {
                return true;
            }
            count += 1;
            count <= 10
        });
    }

    pub fn ranked(&self, difficulty: Difficulty, scope: &str) -> impl Iterator<Item = &Score> {
        self.entries
            .iter()
            .filter(move |entry| entry.difficulty == difficulty.name() && entry.scope == scope)
            .take(10)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use std::{fs, io, path::PathBuf};

    fn path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|directory| directory.join("sudoku").join("scores.json"))
    }

    impl Scores {
        pub fn load() -> Self {
            path()
                .and_then(|path| fs::read_to_string(path).ok())
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default()
        }

        pub fn record(game: &Game) -> io::Result<Self> {
            let Some(path) = path() else {
                return Ok(Self::default());
            };
            let parent = path.parent().expect("score parent");
            fs::create_dir_all(parent)?;
            let lock = fs::File::options()
                .create(true)
                .truncate(false)
                .write(true)
                .open(parent.join("scores.lock"))?;
            // Hold the lock across both the read and atomic replacement.
            fs2::FileExt::lock_exclusive(&lock)?;
            let mut scores = Self::load();
            let date = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            scores.insert(Score::from_game(game, date));
            let temporary = parent.join("scores.tmp");
            fs::write(&temporary, serde_json::to_vec_pretty(&scores)?)?;
            fs::rename(temporary, path)?;
            Ok(scores)
        }
    }
}

pub fn format_time(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_and_caps_each_rules_scope_independently() {
        let mut scores: Scores = serde_json::from_str(
            r#"{"entries":[{"difficulty":"medium","milliseconds":31,"mistakes":0,"hints":0,"date":"2026-01-01"}]}"#,
        ).unwrap();
        for index in 0..15 {
            scores.insert(Score {
                difficulty: "medium".into(),
                scope: "variant".into(),
                milliseconds: 100 - index,
                mistakes: 0,
                hints: 0,
                date: String::new(),
            });
        }
        let classic = scores
            .ranked(Difficulty::Medium, "classic")
            .collect::<Vec<_>>();
        let variant = scores
            .ranked(Difficulty::Medium, "variant")
            .collect::<Vec<_>>();
        assert_eq!(classic.len(), 1);
        assert_eq!(variant.len(), 10);
        assert_eq!(variant[0].milliseconds, 86);
    }
}
