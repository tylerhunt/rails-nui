//! A terminal UI for building and running `rails new` commands.

mod actions;
mod app;
mod catalog;
mod ui;
mod verify;

use std::io;
use std::process::ExitCode;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::DefaultTerminal;

use app::{App, Exit, Overlay, Pane, Screen, Value};
use catalog::{Kind, GROUPS};
use ui::{FINISH_ITEMS, QUIT_ITEMS, RC_ITEMS};
use verify::Verification;

const USAGE: &str = "\
rails-new-tui — a terminal UI for building `rails new` commands

Usage:
  rails-new-tui [APP_PATH]

Arguments:
  APP_PATH      Pre-fill the application path.

Options:
  -h, --help    Show this message.
  -V, --version Show the version.
";

fn main() -> ExitCode {
    let mut app_path = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("rails-new-tui {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            other if other.starts_with('-') => {
                eprintln!("rails-new-tui: unknown option {other}\n\n{USAGE}");
                return ExitCode::from(2);
            }
            other => app_path = Some(other.to_string()),
        }
    }

    let mut app = App::new(app_path);
    let receiver = verify::spawn();

    let terminal = ratatui::init();
    let result = run(terminal, &mut app, receiver);
    ratatui::restore();

    match result {
        Err(e) => {
            eprintln!("rails-new-tui: {e}");
            ExitCode::FAILURE
        }
        Ok(()) => match app.exit {
            Some(Exit::Print) => {
                println!("{}", app.command_line());
                ExitCode::SUCCESS
            }
            Some(Exit::Run) => {
                let argv = app.command();
                println!("$ {}", app.command_line());
                ExitCode::from(actions::run_command(&argv) as u8)
            }
            _ => ExitCode::SUCCESS,
        },
    }
}

fn run(
    mut terminal: DefaultTerminal,
    app: &mut App,
    receiver: Receiver<Verification>,
) -> io::Result<()> {
    while app.exit.is_none() {
        terminal.draw(|frame| ui::draw(frame, app))?;

        if let Ok(verification) = receiver.try_recv() {
            app.verification = verification;
        }

        if !event::poll(Duration::from_millis(100))? {
            continue;
        }
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                handle_key(app, key);
            }
        }
    }
    Ok(())
}

fn handle_key(app: &mut App, key: KeyEvent) {
    if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c')) {
        // Confirm once, but let a second ctrl-c out unconditionally.
        if matches!(app.overlay, Overlay::QuitConfirm { .. }) {
            app.exit = Some(Exit::Quiet);
        } else {
            request_quit(app);
        }
        return;
    }

    // Any keypress dismisses the previous status message.
    let had_status = app.status.take().is_some();

    if app.overlay != Overlay::None {
        handle_overlay_key(app, key);
        return;
    }

    match app.screen {
        Screen::Main => handle_main_key(app, key),
        Screen::Finish => handle_finish_key(app, key, had_status),
    }
}

fn handle_main_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('q') => request_quit(app),
        KeyCode::Esc => {
            app.status =
                Some("Press g to run, copy, or save the command · q to quit".into());
        }
        KeyCode::Char('?') => app.overlay = Overlay::Help,
        KeyCode::Char('v') => app.overlay = Overlay::Report,
        KeyCode::Char('g') => {
            app.screen = Screen::Finish;
            app.finish_index = 0;
        }
        KeyCode::Char('p') => {
            app.group = 0;
            app.cursor[0] = 0;
            app.pane = Pane::Options;
            app.edit_current();
        }
        KeyCode::Char('R') => app.reset(),
        KeyCode::Tab | KeyCode::BackTab => {
            app.pane = if app.pane == Pane::Groups { Pane::Options } else { Pane::Groups };
        }
        KeyCode::Left | KeyCode::Char('h') => app.pane = Pane::Groups,
        KeyCode::Right | KeyCode::Char('l') => app.pane = Pane::Options,
        KeyCode::Up | KeyCode::Char('k') => move_cursor(app, -1),
        KeyCode::Down | KeyCode::Char('j') => move_cursor(app, 1),
        KeyCode::Home => set_cursor(app, 0),
        KeyCode::End => set_cursor(app, usize::MAX),
        KeyCode::Char(' ') => {
            if app.pane == Pane::Options {
                app.toggle_current();
            } else {
                app.pane = Pane::Options;
            }
        }
        KeyCode::Enter => {
            if app.pane == Pane::Groups {
                app.pane = Pane::Options;
            } else {
                app.edit_current();
            }
        }
        KeyCode::Char('c') | KeyCode::Delete | KeyCode::Backspace
            if app.pane == Pane::Options =>
        {
            app.clear_current()
        }
        _ => {}
    }
}

fn move_cursor(app: &mut App, delta: isize) {
    let len = match app.pane {
        Pane::Groups => GROUPS.len(),
        Pane::Options => app.current_group().opts.len(),
    };
    let current = match app.pane {
        Pane::Groups => app.group,
        Pane::Options => app.current_index(),
    };
    let next = (current as isize + delta).rem_euclid(len as isize) as usize;
    match app.pane {
        Pane::Groups => app.group = next,
        Pane::Options => app.cursor[app.group] = next,
    }
}

fn set_cursor(app: &mut App, index: usize) {
    let len = match app.pane {
        Pane::Groups => GROUPS.len(),
        Pane::Options => app.current_group().opts.len(),
    };
    let index = index.min(len - 1);
    match app.pane {
        Pane::Groups => app.group = index,
        Pane::Options => app.cursor[app.group] = index,
    }
}

fn handle_finish_key(app: &mut App, key: KeyEvent, had_status: bool) {
    match key.code {
        KeyCode::Esc | KeyCode::Left => app.screen = Screen::Main,
        KeyCode::Char('q') => request_quit(app),
        KeyCode::Up | KeyCode::Char('k') => {
            app.finish_index =
                (app.finish_index + FINISH_ITEMS.len() - 1) % FINISH_ITEMS.len();
        }
        KeyCode::Down | KeyCode::Char('j') => {
            app.finish_index = (app.finish_index + 1) % FINISH_ITEMS.len();
        }
        KeyCode::Enter | KeyCode::Right | KeyCode::Char(' ') => activate_finish(app),
        KeyCode::Char('r') => {
            app.finish_index = 0;
            activate_finish(app);
        }
        KeyCode::Char('c') => {
            app.finish_index = 1;
            activate_finish(app);
        }
        KeyCode::Char('p') => {
            app.finish_index = 2;
            activate_finish(app);
        }
        KeyCode::Char('s') => {
            app.finish_index = 3;
            activate_finish(app);
        }
        _ => {
            // Swallow the keypress that only dismissed a status message.
            let _ = had_status;
        }
    }
}

/// Quit, but confirm first if there's anything to lose.
fn request_quit(app: &mut App) {
    if app.has_unsaved_work() {
        app.overlay = Overlay::QuitConfirm { index: 0 };
    } else {
        app.exit = Some(Exit::Quiet);
    }
}

fn activate_finish(app: &mut App) {
    let needs_path = matches!(app.finish_index, 0..=2);
    if needs_path && app.app_path().is_none() {
        app.status = Some("Set an app path first (Esc, then p)".into());
        return;
    }

    match app.finish_index {
        0 => app.exit = Some(Exit::Run),
        1 => match actions::copy_to_clipboard(&app.command_line()) {
            Ok(msg) => {
                app.mark_saved();
                app.status = Some(msg);
            }
            Err(e) => app.status = Some(format!("Copy failed: {e}")),
        },
        2 => app.exit = Some(Exit::Print),
        3 => open_rc_confirm(app),
        _ => app.screen = Screen::Main,
    }
}

fn open_rc_confirm(app: &mut App) {
    let flags = app.flags();
    if flags.is_empty() {
        app.status = Some("No flags selected, nothing to save".into());
        return;
    }
    let Some(path) = actions::railsrc_path() else {
        app.status = Some("Can't locate a home directory for the rc file".into());
        return;
    };
    let existing = actions::read_railsrc(&path);
    app.overlay = Overlay::RcConfirm {
        index: if existing.is_some() { 1 } else { 0 },
        existing,
        path: path.display().to_string(),
    };
}

fn handle_overlay_key(app: &mut App, key: KeyEvent) {
    // Detach the overlay so its handler can also reach into `app`.
    let mut overlay = std::mem::replace(&mut app.overlay, Overlay::None);
    let keep = match &mut overlay {
        Overlay::None => false,
        Overlay::Help | Overlay::Report => {
            !matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | '?' | 'v'))
        }
        Overlay::TextEdit { buf, cursor } => match key.code {
            KeyCode::Esc => false,
            KeyCode::Enter => {
                let value = buf.trim().to_string();
                app.set_current(Value::Str((!value.is_empty()).then_some(value)));
                false
            }
            KeyCode::Char(c) => {
                let index = byte_index(buf, *cursor);
                buf.insert(index, c);
                *cursor += 1;
                true
            }
            KeyCode::Backspace => {
                if *cursor > 0 {
                    let index = byte_index(buf, *cursor - 1);
                    buf.remove(index);
                    *cursor -= 1;
                }
                true
            }
            KeyCode::Delete => {
                if *cursor < buf.chars().count() {
                    let index = byte_index(buf, *cursor);
                    buf.remove(index);
                }
                true
            }
            KeyCode::Left => {
                *cursor = cursor.saturating_sub(1);
                true
            }
            KeyCode::Right => {
                *cursor = (*cursor + 1).min(buf.chars().count());
                true
            }
            KeyCode::Home => {
                *cursor = 0;
                true
            }
            KeyCode::End => {
                *cursor = buf.chars().count();
                true
            }
            _ => true,
        },
        Overlay::ChoicePick { index } => {
            let Kind::Choice { values, .. } = app.current_opt().kind else { return };
            let len = values.len() + 1;
            match key.code {
                KeyCode::Esc => false,
                KeyCode::Up | KeyCode::Char('k') => {
                    *index = (*index + len - 1) % len;
                    true
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    *index = (*index + 1) % len;
                    true
                }
                KeyCode::Enter | KeyCode::Char(' ') => {
                    // Entry 0 is "leave unset"; the rest map onto `values`.
                    let value = (*index > 0).then(|| values[*index - 1].to_string());
                    app.set_current(Value::Str(value));
                    false
                }
                _ => true,
            }
        }
        Overlay::QuitConfirm { index } => match key.code {
            KeyCode::Esc => false,
            KeyCode::Left | KeyCode::Char('h') => {
                *index = (*index + QUIT_ITEMS.len() - 1) % QUIT_ITEMS.len();
                true
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
                *index = (*index + 1) % QUIT_ITEMS.len();
                true
            }
            KeyCode::Enter => {
                match *index {
                    0 => {
                        app.screen = Screen::Finish;
                        app.finish_index = 0;
                    }
                    1 => app.exit = Some(Exit::Quiet),
                    _ => {}
                }
                false
            }
            _ => true,
        },
        Overlay::RcConfirm { index, path, .. } => match key.code {
            KeyCode::Esc => false,
            KeyCode::Left | KeyCode::Char('h') => {
                *index = (*index + RC_ITEMS.len() - 1) % RC_ITEMS.len();
                true
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
                *index = (*index + 1) % RC_ITEMS.len();
                true
            }
            KeyCode::Enter => {
                if *index < 2 {
                    let append = *index == 1;
                    let path = std::path::PathBuf::from(&*path);
                    let flags = app.flags();
                    app.status = Some(match actions::write_railsrc(&path, &flags, append) {
                        Ok(()) => {
                            app.mark_saved();
                            let verb = if append { "Appended" } else { "Wrote" };
                            format!("{verb} {} flag(s) to {}", flags.len(), path.display())
                        }
                        Err(e) => format!("Could not write {}: {e}", path.display()),
                    });
                }
                false
            }
            _ => true,
        },
    };

    if keep {
        app.overlay = overlay;
    }
}

/// Byte offset of the `n`th character, for editing multi-byte input.
fn byte_index(s: &str, n: usize) -> usize {
    s.char_indices().nth(n).map_or(s.len(), |(i, _)| i)
}
