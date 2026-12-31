use crate::{
    engine::Difficulty,
    game::Game,
    rules::Config,
    scores::{Score, Scores, format_time},
};
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct BrowserGame(Game);

fn error(message: impl std::fmt::Display) -> JsError {
    JsError::new(&message.to_string())
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
enum Command {
    Select(usize),
    Move((isize, isize)),
    Digit(u8),
    ToggleNotes,
    Candidates,
    Erase,
    Undo,
    Redo,
    Hint,
    RevealSolution,
    Replay,
}

#[wasm_bindgen]
impl BrowserGame {
    #[wasm_bindgen(constructor)]
    pub fn new(level: &str, seed: &str, rules: &str) -> Result<BrowserGame, JsError> {
        let config = Config::from_json(rules).map_err(error)?;
        let seed = seed
            .parse()
            .map_err(|_| error("Enter an unsigned 64-bit seed."))?;
        let game = Game::new(level.parse().map_err(error)?, seed, config).map_err(error)?;
        Ok(Self(game))
    }

    pub fn restore(save: &str) -> Result<BrowserGame, JsError> {
        Game::load(save).map(Self).map_err(error)
    }

    pub fn save(&self) -> Result<String, JsError> {
        self.0.save().map_err(error)
    }

    pub fn dispatch(&mut self, command: &str) -> Result<(), JsError> {
        let game = &mut self.0;
        match serde_json::from_str(command).map_err(error)? {
            Command::Select(cell) => game.select(cell),
            Command::Move((x, y)) => game.move_cursor(x, y),
            Command::Digit(value) => game.set(value),
            Command::ToggleNotes => game.pencil = !game.pencil,
            Command::Candidates => game.auto_notes(),
            Command::Erase => game.erase(),
            Command::Undo => game.undo(),
            Command::Redo => game.redo(),
            Command::Hint => game.hint(),
            Command::RevealSolution => game.reveal_solution(),
            Command::Replay => game.restart(),
        }
        Ok(())
    }

    pub fn state(&self) -> String {
        let game = &self.0;
        json!({
            "cells": game.cells().collect::<Vec<_>>(),
            "cursor": game.cursor,
            "filled": game.filled(),
            "difficulty": game.difficulty(),
            "analysis": game.analysis(),
            "seed": game.seed().to_string(),
            "rules": game.config,
            "variant": game.config.label(),
            "elapsed": format_time(game.elapsed()),
            "mistakes": game.mistakes,
            "hints": game.hints,
            "notes": game.pencil,
            "solved": game.won(),
            "status": game.status,
            "canUndo": game.can_undo(),
            "canRedo": game.can_redo(),
        })
        .to_string()
    }

    pub fn elapsed(&self) -> String {
        format_time(self.0.elapsed())
    }

    pub fn record(&self, database: &str, date: String) -> Result<Option<String>, JsError> {
        if !self.0.won() || self.0.recorded() {
            return Ok(None);
        }
        let mut scores: Scores = serde_json::from_str(database).map_err(error)?;
        scores.insert(Score::from_game(&self.0, date));
        serde_json::to_string(&scores).map(Some).map_err(error)
    }

    pub fn mark_recorded(&mut self) {
        self.0.mark_recorded();
    }

    pub fn rankings(&self, database: &str) -> Result<String, JsError> {
        let scores: Scores = serde_json::from_str(database).map_err(error)?;
        let list: Vec<_> = scores
            .ranked(self.0.difficulty(), &self.0.config.scope())
            .map(|score| {
                json!({
                    "time": format_time(std::time::Duration::from_millis(score.milliseconds)),
                    "mistakes": score.mistakes, "hints": score.hints, "date": score.date,
                })
            })
            .collect();
        serde_json::to_string(&list).map_err(error)
    }
}

#[wasm_bindgen]
pub fn default_rules() -> String {
    serde_json::to_string_pretty(&Config::default()).expect("serializable rules")
}

#[wasm_bindgen]
pub fn grade_names() -> Vec<String> {
    [
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Expert,
    ]
    .map(|level| level.name().into())
    .to_vec()
}
