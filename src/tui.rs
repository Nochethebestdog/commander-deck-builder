use crate::deck;
use crate::model::{Deck, DeckRequest};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs, Wrap},
};
use std::io::{self, Stdout};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Commander,
    Bracket,
    Theme,
    WinCondition,
    Includes,
    Excludes,
}

impl Field {
    fn all() -> [Self; 6] {
        [
            Self::Commander,
            Self::Bracket,
            Self::Theme,
            Self::WinCondition,
            Self::Includes,
            Self::Excludes,
        ]
    }
}

struct App {
    field: usize,
    commander: String,
    bracket: u8,
    theme: String,
    win_condition: String,
    includes: String,
    excludes: String,
    deck: Option<Deck>,
    deck_state: ListState,
    status: String,
}

impl App {
    fn new() -> Self {
        let mut deck_state = ListState::default();
        deck_state.select(Some(0));
        Self {
            field: 0,
            commander: String::new(),
            bracket: 3,
            theme: String::new(),
            win_condition: String::new(),
            includes: String::new(),
            excludes: String::new(),
            deck: None,
            deck_state,
            status: "Enter a commander, then press Enter to generate.".to_string(),
        }
    }

    fn active_field(&self) -> Field {
        Field::all()[self.field]
    }

    fn value_mut(&mut self, field: Field) -> &mut String {
        match field {
            Field::Commander => &mut self.commander,
            Field::Theme => &mut self.theme,
            Field::WinCondition => &mut self.win_condition,
            Field::Includes => &mut self.includes,
            Field::Excludes => &mut self.excludes,
            Field::Bracket => unreachable!("bracket uses a numeric control"),
        }
    }

    fn insert(&mut self, ch: char) {
        match self.active_field() {
            Field::Bracket => {
                if ch.is_ascii_digit() {
                    if let Some(value) = ch.to_digit(10) {
                        self.bracket = value.clamp(1, 5) as u8;
                    }
                }
            }
            field => {
                self.value_mut(field).push(ch);
            }
        }
    }

    fn backspace(&mut self) {
        if let Field::Bracket = self.active_field() {
            return;
        }
        if let Field::Commander
        | Field::Theme
        | Field::WinCondition
        | Field::Includes
        | Field::Excludes = self.active_field()
        {
            let field = self.active_field();
            self.value_mut(field).pop();
        }
    }

    fn split(value: &str) -> Vec<String> {
        value
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(str::to_string)
            .collect()
    }

    fn generate(&mut self) {
        if self.commander.trim().is_empty() {
            self.status = "Commander is required.".to_string();
            return;
        }

        let request = DeckRequest {
            commander: self.commander.trim().to_string(),
            bracket: self.bracket,
            theme: (!self.theme.trim().is_empty()).then(|| self.theme.trim().to_string()),
            win_condition: (!self.win_condition.trim().is_empty())
                .then(|| self.win_condition.trim().to_string()),
            budget: None,
            include: Self::split(&self.includes),
            exclude: Self::split(&self.excludes),
        };

        self.deck = Some(deck::build(&request));
        self.deck_state.select(Some(0));
        self.status = format!(
            "Generated 100-card rough draft for {}.",
            self.commander.trim()
        );
    }

    fn move_deck(&mut self, delta: isize) {
        let Some(deck) = &self.deck else {
            return;
        };
        let len = deck.cards.len();
        if len == 0 {
            return;
        }
        let current = self.deck_state.selected().unwrap_or(0);
        let next = if delta.is_negative() {
            current.saturating_sub(1)
        } else {
            (current + 1).min(len - 1)
        };
        self.deck_state.select(Some(next));
    }
}

pub fn run() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = ratatui::backend::CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = event_loop(&mut terminal);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    result
}

fn event_loop(
    terminal: &mut Terminal<ratatui::backend::CrosstermBackend<Stdout>>,
) -> io::Result<()> {
    let mut app = App::new();

    loop {
        terminal.draw(|frame| draw(frame, &mut app))?;

        if let Event::Key(key) = event::read()? {
            if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
                break;
            }

            match key.code {
                KeyCode::Esc => break,
                KeyCode::Tab => app.field = (app.field + 1) % Field::all().len(),
                KeyCode::BackTab => {
                    app.field = if app.field == 0 {
                        Field::all().len() - 1
                    } else {
                        app.field - 1
                    };
                }
                KeyCode::Enter => {
                    if app.field == Field::all().len() - 1 {
                        app.generate();
                    } else {
                        app.generate();
                    }
                }
                KeyCode::Up => app.move_deck(-1),
                KeyCode::Down => app.move_deck(1),
                KeyCode::Backspace => app.backspace(),
                KeyCode::Char(ch) => app.insert(ch),
                _ => {}
            }
        }
    }

    Ok(())
}

fn draw(frame: &mut Frame, app: &mut App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let tabs = Tabs::new(["Build", "Deck", "Export"])
        .select(0)
        .style(Style::default().fg(Color::Gray))
        .highlight_style(
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Commander Deck Builder"),
        );
    frame.render_widget(tabs, root[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(root[1]);

    draw_form(frame, app, body[0]);
    draw_deck(frame, app, body[1]);

    let help = Paragraph::new(Line::from(vec![
        Span::styled("Tab", Style::default().fg(Color::Yellow)),
        Span::raw(" next field  "),
        Span::styled("Enter", Style::default().fg(Color::Yellow)),
        Span::raw(" generate  "),
        Span::styled("Up/Down", Style::default().fg(Color::Yellow)),
        Span::raw(" browse  "),
        Span::styled("Esc", Style::default().fg(Color::Yellow)),
        Span::raw(" quit"),
    ]))
    .block(Block::default().borders(Borders::ALL));
    frame.render_widget(help, root[2]);
}

fn draw_form(frame: &mut Frame, app: &App, area: Rect) {
    let fields = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3); 6])
        .split(area);

    for (index, field) in Field::all().iter().enumerate() {
        let active = index == app.field;
        let (title, value) = match field {
            Field::Commander => ("Commander", app.commander.as_str()),
            Field::Bracket => (
                "Bracket",
                match app.bracket {
                    1 => "1 Exhibition",
                    2 => "2 Core",
                    3 => "3 Upgraded",
                    4 => "4 Optimized",
                    _ => "5 cEDH",
                },
            ),
            Field::Theme => ("Theme", app.theme.as_str()),
            Field::WinCondition => ("Win Condition", app.win_condition.as_str()),
            Field::Includes => ("Forced Includes", app.includes.as_str()),
            Field::Excludes => ("Forced Excludes", app.excludes.as_str()),
        };
        let style = if active {
            Style::default().fg(Color::Black).bg(Color::Yellow)
        } else {
            Style::default().fg(Color::Gray)
        };
        let widget = Paragraph::new(value)
            .style(style)
            .wrap(Wrap { trim: false })
            .block(Block::default().borders(Borders::ALL).title(title));
        frame.render_widget(widget, fields[index]);
    }
}

fn draw_deck(frame: &mut Frame, app: &mut App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title("Generated Deck");

    let Some(deck) = &app.deck else {
        frame.render_widget(Paragraph::new(app.status.as_str()).block(block), area);
        return;
    };

    let items: Vec<ListItem> = deck
        .cards
        .iter()
        .map(|entry| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{:>3}  ", entry.card.cmc as u8),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::raw(entry.card.name.clone()),
                Span::styled(
                    format!("  [{}]", entry.role),
                    Style::default().fg(Color::Cyan),
                ),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().fg(Color::Black).bg(Color::Yellow))
        .highlight_symbol("> ");
    frame.render_stateful_widget(list, area, &mut app.deck_state);
}
