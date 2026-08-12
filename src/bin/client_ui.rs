#![allow(unused)]

use std::{
    collections::HashMap, env, io::{BufRead, BufReader, Read, Write}, net::TcpStream, sync::mpsc::{self, Receiver}, thread, time::Duration
};

use ratatui::{
    crossterm::{event::{Event, KeyCode}, 
    terminal::enable_raw_mode}, 
    layout::{Constraint, Direction::{Horizontal, Vertical}, Layout, Position}, 
    style::{Color, Modifier, Style, Styled, Stylize}, 
    text::{Line, Span, Text}, 
    widgets::{Block, Borders, List, ListItem, Paragraph, Widget, Wrap}, 
    *
};

use crossterm::*;
use color_eyre::*;

fn main() -> Result<()> {
    color_eyre::install();

    let addr = env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:7878".to_string());

    let stream = TcpStream::connect(&addr)
        .expect("Failed to connect to server, did you enter the correct server address?");

    let reader_stream = stream.try_clone().expect("Failed to clone TcpStream");
    let (tx, rx) = mpsc::channel();

    thread::spawn(move || {
        let reader = BufReader::new(reader_stream);

        for line in reader.lines() {
            match line {
                Ok(message) => {
                    if tx.send(message).is_err() {
                        break;
                    }
                },
                Err(e) => {
                    eprintln!("Error sending message: {e}");
                    break;
                }
            }
        }
    });

    let terminal = ratatui::init();
    let result = App::new(stream, rx).run(terminal);
    ratatui::restore();
    result
}

struct App {
    scroll : u16,
    input : String,
    character_index : usize,
    input_mode : InputMode,
    messages : Vec<String>,
    stream : TcpStream,
    incoming_messages : Receiver<String>,
    sender_color : HashMap<String, Color>,
}

enum InputMode {
    Normal,
    Editing,
}

impl App {
    fn new(stream : TcpStream, rx : Receiver<String>) -> Self {
        Self { 
            scroll: 0, 
            input: String::new(), 
            character_index: 0, 
            input_mode: InputMode::Normal, 
            messages: Vec::new(), 
            stream,
            incoming_messages : rx,
            sender_color : HashMap::new(),
        }
    }

    fn clamp_cursor(&self, new_cursor_pos: usize) -> usize {
        new_cursor_pos.clamp(0, self.input.chars().count())
    }

    fn cursor_left(&mut self) {
        let cursor_moved_left = self.character_index.saturating_sub(1);
        self.character_index = self.clamp_cursor(cursor_moved_left)
    }

    fn cursor_right(&mut self) {
        let cursor_moved_right = self.character_index.saturating_add(1);
        self.character_index = self.clamp_cursor(cursor_moved_right)
    }

    fn enter_char(&mut self, new_char: char) {
        let index = self.byte_index();
        self.input.insert(index, new_char);
        self.cursor_right();
    }

    fn byte_index(&self) -> usize {
        self.input
            .char_indices()
            .map(|(i, _)| i)
            .nth(self.character_index)
            .unwrap_or(self.input.len())
    }

    fn delete_char(&mut self) {
        let cursor_not_leftmost = self.character_index != 0;

        if cursor_not_leftmost {
            let current_index = self.character_index;
            let left_current_index = current_index - 1;

            let before_char_to_delete = self.input.chars().take(left_current_index);
            let after_char_to_delete = self.input.chars().skip(current_index);

            self.input = before_char_to_delete.chain(after_char_to_delete).collect();
            self.cursor_left();
        }
    }

    fn reset_cursor(&mut self) {
        self.character_index = 0;
    }

    fn submit_message(&mut self) {
        let message = self.input.clone();

        writeln!(self.stream, "{message}").expect("Unable to write message to server");
        
        self.messages.push(message);
        self.input.clear();
        self.reset_cursor();
    }

    fn run(mut self, mut terminal : DefaultTerminal) -> Result<()> {

        loop {  

            while let Ok(message) = self.incoming_messages.try_recv() {
                self.messages.push(message);
            }

            //rendering
            terminal.draw(|frame| self.render(frame))?;

            //event handling
            if event::poll(Duration::from_millis(50))? {

                if let Some(key) = event::read()?.as_key_press_event() {
                    match self.input_mode {
                        InputMode::Normal => {
                            match key.code {
                                KeyCode::Char('e') => {
                                    self.input_mode = InputMode::Editing;
                                },
                                KeyCode::Char('q') => {
                                    return Ok(());
                                }
                                _ => {}
                            }
                        }
                        InputMode::Editing if key.kind == event::KeyEventKind::Press => match key.code {
                            KeyCode::Enter => self.submit_message(),
                            KeyCode::Char(to_insert) => self.enter_char(to_insert),
                            KeyCode::Backspace => self.delete_char(),
                            KeyCode::Left => self.cursor_left(),
                            KeyCode::Right => self.cursor_right(),
                            KeyCode::Esc => self.input_mode = InputMode::Normal,
                            _ => {}
                        }
                        _ => {},
                        InputMode::Editing => {}
                    }
                    
                }

            }

        }
        
        Ok(())
    }

    fn render(&mut self, frame : &mut Frame) {
        let outer_layout = Layout::default()
            .direction(Vertical)
            .margin(1)
            .constraints(vec![
                Constraint::Percentage(8),
                Constraint::Percentage(80),
                Constraint::Min(12),
            ])
            .split(frame.area());

        let inner_layout = Layout::default()
            .direction(Vertical)
            .margin(0)
            .constraints(vec![
                Constraint::Percentage(10),
                Constraint::Percentage(90),
            ])
            .split(outer_layout[2]);

        let title = String::from("Terminal Messenger");
        let title_widget = Paragraph::new(title)
                .style(Style::default().fg(Color::Blue))
                .centered()
                .bold()
                .block(Block::bordered());

    //OUTER WIDGETS
        let title_block = frame.render_widget(
            title_widget,
            outer_layout[0]
        );

    //INNER WIDGETS

    let (msg, style) = match self.input_mode {
        InputMode::Normal => (
            vec![
                "Press ".into(),
                "q".bold(),
                " to exit ".into(),
                "e".bold(),
                " to start editing".bold(),
                ],
            Style::default().add_modifier(Modifier::RAPID_BLINK),
        ),
        InputMode::Editing => (
            vec![
                "Press ".into(),
                "Esc".bold(),
                " to stop editing ".into(),
                "Enter".bold(),
                " to send the message".bold(),
                ],
            Style::default(),
        ),
    };
                
    let text = Text::from(Line::from(msg)).patch_style(style);
    let help_block = frame.render_widget(
        Paragraph::new(text), 
        inner_layout[0]
    );
                
    let input = Paragraph::new(self.input.as_str())
        .style(match self.input_mode {
            InputMode::Normal => Style::default(),
            InputMode::Editing => Style::default().fg(Color::LightYellow),
        })
        .block(Block::bordered().title("Input"))
        .wrap(Wrap { trim: true })
        .scroll((self.scroll,0));
        
    let msg_block = frame.render_widget(
        input
        ,
            inner_layout[1]
        );

    match self.input_mode {
        InputMode::Normal => {},
        #[expect(clippy::cast_possible_truncation)]
        InputMode::Editing => frame.set_cursor_position(Position::new(
            inner_layout[1].x + self.character_index as u16 + 1,
            inner_layout[1].y + 1,
        )),
    }

    let my_addr = self.stream
        .local_addr()
        .map(|addr| addr.to_string())
        .unwrap_or_default();

    let raw_messages = self.messages.clone();

    let messages : Vec<ListItem> = raw_messages
        .iter()
        .map(|(msg)| {
            let (sender, text) = match msg.split_once('|') {
                Some((addr, text)) if addr == my_addr => ("Me", text),
                Some((addr, text)) => (addr, text),
                None => ("Me", msg.as_str()),
            };

            let color = self.color_for(sender);

            let content = Line::from(vec![
                Span::styled(
                    format!("{sender}: "),
                    Style::default()
                        .fg(color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    text,
                    Style::default().fg(color),
                ),
            ]);

            ListItem::new(content)
        })
        .collect();

    let messages_clone = messages.clone();

    let messages_widget = List::new(messages)
        .block(Block::bordered().title("Messages"))
        .style(if messages_clone.is_empty() {
                Style::default()
            } else {
                Style::default().fg(Color::LightGreen)
            }
    );

    frame.render_widget(messages_widget, outer_layout[1]);

    
    }

    fn rnd_color() -> Color {
        const COLORS: [Color; 13] = [
            Color::Blue,
            Color::Cyan,
            Color::Green,
            Color::LightBlue,
            Color::LightCyan,
            Color::LightGreen,
            Color::LightMagenta,
            Color::LightRed,
            Color::LightYellow,
            Color::Magenta,
            Color::Red,
            Color::White,
            Color::Yellow,
        ];

        COLORS[rand::random_range(0..COLORS.len())]
    }

    fn color_for(&mut self, sender: &str) -> Color {
        *self.sender_color
            .entry(sender.to_owned())
            .or_insert_with(Self::rnd_color)
    }

}