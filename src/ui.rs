use crate::{
    cli::Options,
    engine::random_seed,
    game::{Game, Highlight},
    scores::{Scores, format_time},
};
use crossterm::{
    cursor::{Hide, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph, Widget, Wrap},
};
use std::{
    io::{self, stdout},
    time::Duration,
};

pub struct App {
    game: Game,
    scores: Scores,
    panel: Panel,
    palette: Palette,
    geometry: Option<Geometry>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Play,
    Help,
    Scores,
    Hint,
}

#[derive(Clone, Copy)]
struct Palette {
    base: Color,
    board: Color,
    tint: Color,
    same: Color,
    active: Color,
    ink: Color,
    muted: Color,
    accent: Color,
    line: Color,
    strong: Color,
    alert: Color,
    error_bg: Color,
    logic_bg: Color,
}

const fn rgb(value: u32) -> Color {
    Color::Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

impl Palette {
    fn new(light: bool) -> Self {
        if light {
            Self {
                base: rgb(0xf1f0eb),
                board: rgb(0xfdfcf8),
                tint: rgb(0xe4eeed),
                same: rgb(0xc0dfdd),
                active: rgb(0x9dcecb),
                ink: rgb(0x182b31),
                muted: rgb(0x516568),
                accent: rgb(0x135e60),
                line: rgb(0xb9c7c7),
                strong: rgb(0x46656b),
                alert: rgb(0x952b3c),
                error_bg: rgb(0xf9d9db),
                logic_bg: rgb(0xf8e2a8),
            }
        } else {
            Self {
                base: rgb(0x101b23),
                board: rgb(0x172732),
                tint: rgb(0x1d343f),
                same: rgb(0x28505b),
                active: rgb(0x356971),
                ink: rgb(0xe8f1f0),
                muted: rgb(0x9eb5be),
                accent: rgb(0x93e2d9),
                line: rgb(0x304854),
                strong: rgb(0x72919d),
                alert: rgb(0xffa5aa),
                error_bg: rgb(0x572f3b),
                logic_bg: rgb(0x594a29),
            }
        }
    }

    fn ink(self) -> Style {
        Style::default().fg(self.ink).bg(self.base)
    }
    fn muted(self) -> Style {
        self.ink().fg(self.muted)
    }
    fn accent(self) -> Style {
        self.ink().fg(self.accent).add_modifier(Modifier::BOLD)
    }
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        let guard = Self;
        execute!(stdout(), EnterAlternateScreen, EnableMouseCapture, Hide)?;
        Ok(guard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(stdout(), Show, DisableMouseCapture, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

#[derive(Clone, Copy)]
struct Geometry {
    board: Rect,
    aside: Rect,
    width: u16,
    height: u16,
    thin: bool,
}

impl Geometry {
    fn fit(area: Rect) -> Option<Self> {
        let wide = area.width >= 92 && area.height >= 31;
        let aside_width = if wide { 31 } else { 0 };
        let available = area.width.saturating_sub(aside_width);
        let (width, height, thin) = if available >= 66 && area.height >= 45 {
            (6, 3, true)
        } else if available >= 58 && area.height >= 39 {
            (6, 3, false)
        } else if available >= 43 && area.height >= 31 {
            (4, 2, false)
        } else if available >= 22 && area.height >= 17 {
            ((available.saturating_sub(4) / 9).clamp(2, 5), 1, false)
        } else {
            return None;
        };
        let lines = if thin { 10 } else { 4 };
        let board_width = width * 9 + lines;
        let board_height = height * 9 + lines;
        let total_width = board_width + aside_width;
        let x = area.width.saturating_sub(total_width) / 2;
        let y = if wide {
            4 + area.height.saturating_sub(board_height + 8) / 2
        } else {
            3
        };
        let board = Rect::new(x, y, board_width, board_height);
        let aside = Rect::new(
            board.right() + 4,
            y,
            aside_width.saturating_sub(4),
            board_height,
        );
        Some(Self {
            board,
            aside,
            width,
            height,
            thin,
        })
    }

    fn cell(self, index: usize) -> Rect {
        let (x, y) = (index as u16 % 9, index as u16 / 9);
        let lines = |n| if self.thin { n } else { n / 3 };
        Rect::new(
            self.board.x + 1 + x * self.width + lines(x),
            self.board.y + 1 + y * self.height + lines(y),
            self.width,
            self.height,
        )
    }

    fn target(self, x: u16, y: u16) -> Option<usize> {
        (0..81).find(|&index| {
            let cell = self.cell(index);
            x >= cell.x && x < cell.right() && y >= cell.y && y < cell.bottom()
        })
    }

    fn keypad(self, digit: u8) -> Rect {
        let offset = u16::from(digit - 1);
        Rect::new(
            self.aside.x + offset % 3 * 9,
            self.aside.y + 9 + offset / 3 * 2,
            8,
            1,
        )
    }
}

impl App {
    pub fn new(options: Options) -> Result<Self, String> {
        Ok(Self {
            game: Game::new(
                options.difficulty,
                options.seed.unwrap_or_else(random_seed),
                options.config,
            )?,
            scores: Scores::load(),
            panel: Panel::Play,
            palette: Palette::new(options.light),
            geometry: None,
        })
    }

    pub fn run(mut self) -> io::Result<()> {
        let _guard = TerminalGuard::enter()?;
        let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
        loop {
            if self.game.won() && !self.game.recorded() {
                match Scores::record(&self.game) {
                    Ok(scores) => self.scores = scores,
                    Err(error) => self.game.status = format!("Score could not be saved · {error}"),
                }
                self.game.mark_recorded();
            }
            terminal.draw(|frame| self.draw(frame.area(), frame.buffer_mut()))?;
            let next_tick = 1000 - self.game.elapsed().as_millis() % 1000;
            if event::poll(Duration::from_millis(next_tick as u64))? && !self.handle(event::read()?)
            {
                return Ok(());
            }
        }
    }

    fn handle(&mut self, input: Event) -> bool {
        match input {
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                if key.modifiers.contains(KeyModifiers::CONTROL) {
                    match key.code {
                        KeyCode::Char('c') => return false,
                        KeyCode::Char('z') if self.panel == Panel::Play => self.game.undo(),
                        KeyCode::Char('y') if self.panel == Panel::Play => self.game.redo(),
                        _ => {}
                    }
                    return true;
                }
                if key.code == KeyCode::Char('q') {
                    return false;
                }
                if self.panel != Panel::Play {
                    if matches!(key.code, KeyCode::Esc | KeyCode::Char('?' | 's' | 'i')) {
                        self.panel = Panel::Play;
                    }
                    return true;
                }
                match key.code {
                    KeyCode::Esc => return false,
                    KeyCode::Char('?') => self.panel = Panel::Help,
                    KeyCode::Char('s') => {
                        self.scores = Scores::load();
                        self.panel = Panel::Scores;
                    }
                    KeyCode::Char('n') => {
                        match Game::new(
                            self.game.difficulty(),
                            random_seed(),
                            self.game.config.clone(),
                        ) {
                            Ok(game) => self.game = game,
                            Err(error) => self.game.status = error,
                        }
                    }
                    KeyCode::Char('r') => self.game.restart(),
                    KeyCode::Char('p' | ' ') => self.game.pencil = !self.game.pencil,
                    KeyCode::Char('a') => self.game.auto_notes(),
                    KeyCode::Char('u') => self.game.undo(),
                    KeyCode::Char('y') => self.game.redo(),
                    KeyCode::Char('g') => self.game.reveal_solution(),
                    KeyCode::Char('i') => {
                        self.game.hint();
                        if self.geometry.is_some_and(|g| g.aside.width == 0) {
                            self.panel = Panel::Hint;
                        }
                    }
                    KeyCode::Char('x') | KeyCode::Backspace | KeyCode::Delete => self.game.erase(),
                    KeyCode::Up | KeyCode::Char('k') => self.game.move_cursor(0, -1),
                    KeyCode::Down | KeyCode::Char('j') => self.game.move_cursor(0, 1),
                    KeyCode::Left | KeyCode::Char('h') => self.game.move_cursor(-1, 0),
                    KeyCode::Right | KeyCode::Char('l') => self.game.move_cursor(1, 0),
                    KeyCode::Home => self.game.move_cursor(-8, 0),
                    KeyCode::End => self.game.move_cursor(8, 0),
                    KeyCode::Char(value @ '1'..='9') => self.game.set(value as u8 - b'0'),
                    _ => {}
                }
            }
            Event::Mouse(mouse) if self.panel == Panel::Play => {
                if let (Some(geometry), MouseEventKind::Down(button)) = (self.geometry, mouse.kind)
                {
                    if let Some(index) = geometry.target(mouse.column, mouse.row) {
                        self.game.select(index);
                        if button == MouseButton::Right {
                            self.game.pencil = !self.game.pencil;
                        }
                    } else if button == MouseButton::Left && geometry.aside.width > 0 {
                        for value in 1..=9 {
                            let key = geometry.keypad(value);
                            if mouse.row == key.y && (key.x..key.right()).contains(&mouse.column) {
                                self.game.set(value);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        true
    }

    fn draw(&mut self, area: Rect, buffer: &mut Buffer) {
        let p = self.palette;
        buffer.set_style(area, p.ink());
        self.geometry = Geometry::fit(area);
        let Some(g) = self.geometry else {
            put(buffer, 1, 1, "Resize to at least 22×17 · Q quit", p.muted());
            return;
        };
        let x = g.board.x;
        put(buffer, x, 0, "▦  SUDOKU", p.accent());
        let time = format_time(self.game.elapsed());
        let details = if area.width < 42 {
            format!("{time}   Errors {}", self.game.mistakes)
        } else {
            format!(
                "{} · {}  {time}  Errors {}",
                self.game.config.label(),
                self.game.difficulty().name(),
                self.game.mistakes
            )
        };
        if g.height < 3 {
            let notes = self
                .game
                .cells()
                .nth(self.game.cursor)
                .map_or(0, |cell| cell.notes);
            let digits: String = crate::engine::digits(notes)
                .map(|digit| char::from(b'0' + digit))
                .collect();
            if !digits.is_empty() {
                put(buffer, x, 2, &format!("Notes {digits}"), p.accent());
            }
        }
        let offset = if g.aside.width > 0 { x + 13 } else { x };
        let row = u16::from(g.aside.width == 0);
        put(buffer, offset, row, &details, p.muted());
        self.draw_board(g, buffer);
        let footer = g.board.bottom();
        if self.panel != Panel::Play {
            self.draw_panel(g, buffer);
        } else if g.aside.width > 0 {
            self.draw_aside(g, buffer);
        }
        let mode = if self.game.won() {
            "Solved"
        } else if self.game.pencil {
            "Notes"
        } else {
            "Digits"
        };
        if g.aside.width > 0 {
            put(
                buffer,
                x,
                footer + 1,
                "↑↓←→ Move   1–9 Enter   P Mode   A Candidates   U Undo   Y Redo   X Erase",
                p.muted(),
            );
            put(
                buffer,
                x,
                footer + 2,
                "I Hint   S Scores   N New   R Replay   ? Help   Q Quit",
                p.muted(),
            );
        } else {
            let shortcuts = if area.width >= 47 {
                format!("{mode} · ↑↓←→ Move  1–9 Enter  P Mode  A Notes  I Hint")
            } else if area.width >= 32 {
                format!("{mode} · P Mode  A Notes  I Hint")
            } else {
                format!("{mode} · P A I ? Q")
            };
            put(buffer, x, footer, &shortcuts, p.accent());
            put(
                buffer,
                x,
                footer + 1,
                if area.width >= 47 {
                    "U Undo  Y Redo  X Erase  S Scores  N New  R Replay  ? Help  Q Quit"
                } else if area.width >= 32 {
                    "U/Y Undo/Redo  X Erase  ? Help  Q"
                } else {
                    "U/Y Undo/Redo  X Erase"
                },
                p.muted(),
            );
            let status = if self.game.won() && self.game.status.is_empty() {
                "Puzzle solved · N New · R Replay"
            } else {
                &self.game.status
            };
            paragraph(
                buffer,
                Rect::new(
                    x,
                    footer + 2,
                    area.width - x,
                    area.height.saturating_sub(footer + 2),
                ),
                status,
                p.ink(),
            );
        }
    }

    fn draw_board(&self, g: Geometry, buffer: &mut Buffer) {
        let p = self.palette;
        let line = p.ink().bg(p.board).fg(p.line);
        let strong = line.fg(p.strong);
        let vertical: Vec<_> = (0..=9)
            .filter(|n| g.thin || n % 3 == 0)
            .map(|n| {
                if n == 9 {
                    g.board.right() - 1
                } else {
                    g.cell(n).x - 1
                }
            })
            .collect();
        let horizontal: Vec<_> = (0..=9)
            .filter(|n| g.thin || n % 3 == 0)
            .map(|n| {
                if n == 9 {
                    g.board.bottom() - 1
                } else {
                    g.cell(n * 9).y - 1
                }
            })
            .collect();
        for (i, &y) in horizontal.iter().enumerate() {
            let outer = i == 0 || i + 1 == horizontal.len();
            let major = !g.thin || i % 3 == 0;
            let (glyph, style) = if major {
                ("━", strong)
            } else {
                ("─", line)
            };
            for x in g.board.x..g.board.right() {
                put(buffer, x, y, glyph, style);
            }
            for (j, &x) in vertical.iter().enumerate() {
                let edge = if j == 0 {
                    -1
                } else if j + 1 == vertical.len() {
                    1
                } else {
                    0
                };
                let major_column = !g.thin || j % 3 == 0;
                let glyph = match (i, outer, edge, major, major_column) {
                    (0, _, -1, _, _) => "┏",
                    (0, _, 1, _, _) => "┓",
                    (0, _, _, _, true) => "┳",
                    (0, _, _, _, false) => "┯",
                    (_, true, -1, _, _) => "┗",
                    (_, true, 1, _, _) => "┛",
                    (_, true, _, _, true) => "┻",
                    (_, true, _, _, false) => "┷",
                    (_, _, -1, true, _) => "┣",
                    (_, _, 1, true, _) => "┫",
                    (_, _, -1, false, _) => "┠",
                    (_, _, 1, false, _) => "┨",
                    (_, _, _, true, true) => "╋",
                    (_, _, _, true, false) => "┿",
                    (_, _, _, false, true) => "╂",
                    _ => "┼",
                };
                put(buffer, x, y, glyph, style);
            }
        }
        for (j, &x) in vertical.iter().enumerate() {
            let (glyph, style) = if !g.thin || j % 3 == 0 {
                ("┃", strong)
            } else {
                ("│", line)
            };
            for y in g.board.y..g.board.bottom() {
                if !horizontal.contains(&y) {
                    put(buffer, x, y, glyph, style);
                }
            }
        }

        for (i, cell) in self.game.cells().enumerate() {
            let rect = g.cell(i);
            let bg = match cell.highlight {
                Highlight::Selected => p.active,
                _ if cell.conflict => p.error_bg,
                _ if cell.focus => p.logic_bg,
                Highlight::Match => p.same,
                Highlight::Peer => p.tint,
                Highlight::Normal if cell.region => p.tint,
                Highlight::Normal => p.board,
            };
            let style = p.ink().bg(bg);
            buffer.set_style(rect, style);
            let x = rect.x + (rect.width - 1) / 2;
            let y = rect.y + rect.height / 2;
            if cell.value != 0 {
                let digit = if cell.conflict {
                    style.fg(p.alert)
                } else if cell.given {
                    style
                } else {
                    style.fg(p.accent)
                };
                put(
                    buffer,
                    x,
                    y,
                    &cell.value.to_string(),
                    digit.add_modifier(Modifier::BOLD),
                );
            } else if cell.notes != 0 && rect.height == 3 {
                for digit in 1..=9 {
                    if cell.notes & (1 << digit) != 0 {
                        let shift = (rect.width - 3) / 2 + (digit - 1) % 3;
                        put(
                            buffer,
                            rect.x + shift,
                            rect.y + (digit - 1) / 3,
                            &digit.to_string(),
                            style.fg(p.muted),
                        );
                    }
                }
            } else if cell.notes != 0 {
                let notes: String = (1..=9)
                    .filter(|d| cell.notes & (1 << d) != 0)
                    .map(|d| char::from(b'0' + d))
                    .collect();
                let columns = (rect.width - 1) as usize;
                let capacity = columns * rect.height as usize;
                if notes.len() <= capacity {
                    for (dy, part) in notes.as_bytes().chunks(columns).enumerate() {
                        put(
                            buffer,
                            rect.x,
                            rect.y + dy as u16,
                            std::str::from_utf8(part).expect("digits"),
                            style.fg(p.muted),
                        );
                    }
                } else {
                    put(
                        buffer,
                        rect.x,
                        rect.y,
                        &format!("{}·", notes.len()),
                        style.fg(p.muted),
                    );
                }
            } else if cell.highlight == Highlight::Selected {
                put(buffer, x, y, "·", style.fg(p.accent));
            }
        }
    }

    fn draw_aside(&self, g: Geometry, buffer: &mut Buffer) {
        let p = self.palette;
        let x = g.aside.x;
        let y = g.aside.y;
        let title = if self.game.won() {
            "PUZZLE SOLVED"
        } else {
            "SESSION"
        };
        put(buffer, x, y, title, p.accent());
        let filled = self.game.filled();
        put(
            buffer,
            x,
            y + 1,
            &format!("{filled} of 81 cells filled"),
            p.ink(),
        );
        let bars = filled * 24 / 81;
        put(buffer, x, y + 2, &"━".repeat(24), p.muted().fg(p.line));
        put(buffer, x, y + 2, &"━".repeat(bars), p.accent());
        put(
            buffer,
            x,
            y + 4,
            &format!("Seed {}", self.game.seed()),
            p.muted(),
        );
        let analysis = self.game.analysis();
        let grade = if analysis.solved {
            analysis.grade.name()
        } else {
            "stalled"
        };
        put(buffer, x, y + 5, &format!("Logic  {grade}"), p.muted());
        put(
            buffer,
            x,
            y + 7,
            if self.game.pencil {
                " DIGITS     [ NOTES ]"
            } else {
                "[ DIGITS ]    NOTES"
            },
            p.accent(),
        );
        for value in 1..=9 {
            let cell = g.keypad(value);
            put(
                buffer,
                cell.x,
                cell.y,
                &format!("   {value}    "),
                p.ink().bg(p.board),
            );
        }
        put(
            buffer,
            x,
            y + 16,
            &format!("{} hints used", self.game.hints),
            p.muted(),
        );
        paragraph(
            buffer,
            Rect::new(x, y + 18, g.aside.width, g.aside.height.saturating_sub(18)),
            &self.game.status,
            p.ink(),
        );
    }

    fn draw_panel(&self, g: Geometry, buffer: &mut Buffer) {
        let p = self.palette;
        let area = if g.aside.width > 0 { g.aside } else { g.board };
        let (title, text) = if self.panel == Panel::Help {
            (" CONTROLS ", "Arrows / hjkl  Move\n1–9  Enter digit or note\nP / Space  Switch mode\nA  Fill candidates\nU / Y  Undo / redo\nX / Delete  Erase\nI  Apply logical hint\nG  Reveal solution (practice)\nS  Rankings\nN / R  New / replay\nRight click  Switch mode\nEsc  Close    Q  Quit".to_owned())
        } else if self.panel == Panel::Hint {
            (
                " LOGICAL HINT ",
                format!("{}\n\nEsc  Close", self.game.status),
            )
        } else {
            let scope = self.game.config.scope();
            let entries: Vec<_> = self
                .scores
                .ranked(self.game.difficulty(), &scope)
                .enumerate()
                .map(|(i, item)| {
                    format!(
                        "{:>2}. {}   H{} E{}",
                        i + 1,
                        format_time(Duration::from_millis(item.milliseconds)),
                        item.hints,
                        item.mistakes
                    )
                })
                .collect();
            let summary = if entries.is_empty() {
                "No recorded solves".into()
            } else {
                entries.join("\n")
            };
            (
                " RANKINGS ",
                format!(
                    "{} · {}\n\n{}\n\nEsc  Close",
                    self.game.config.label(),
                    self.game.difficulty().name(),
                    summary
                ),
            )
        };
        buffer.set_style(area, p.ink().bg(p.board));
        Paragraph::new(text)
            .style(p.ink().bg(p.board))
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(p.muted())
                    .title(Line::styled(title, p.accent())),
            )
            .render(area, buffer);
    }
}

fn put(buffer: &mut Buffer, x: u16, y: u16, text: &str, style: Style) {
    if x < buffer.area.right() && y < buffer.area.bottom() {
        buffer.set_stringn(x, y, text, (buffer.area.right() - x) as usize, style);
    }
}

fn paragraph(buffer: &mut Buffer, area: Rect, text: &str, style: Style) {
    Paragraph::new(text)
        .style(style)
        .wrap(Wrap { trim: true })
        .render(area, buffer);
}
