use sudoku::{cli, engine, logic, rules::Rules, ui::App};

fn run() -> Result<(), String> {
    match cli::parse(std::env::args().skip(1))? {
        cli::Action::Play(options) => App::new(options)?.run().map_err(|error| error.to_string()),
        cli::Action::Generate(options) => {
            let seed = options.seed.unwrap_or_else(engine::random_seed);
            let puzzle = engine::generate_with(options.difficulty, seed, &options.config)?;
            println!("{}", engine::encode(&puzzle.puzzle));
            Ok(())
        }
        cli::Action::Solve(text, config) => {
            let rules = Rules::new(&config);
            let mut board = engine::parse_with(&text, &rules)?;
            if !engine::solve_with(&mut board, &rules) {
                return Err("puzzle has no solution".into());
            }
            println!("{}", engine::encode(&board));
            Ok(())
        }
        cli::Action::Analyze(text, config) => {
            let rules = Rules::new(&config);
            let board = engine::parse_with(&text, &rules)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&logic::analyze(&board, &rules))
                    .map_err(|error| error.to_string())?
            );
            Ok(())
        }
        cli::Action::Print(text) => {
            println!("{text}");
            Ok(())
        }
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("sudoku: {error}");
        std::process::exit(1);
    }
}
