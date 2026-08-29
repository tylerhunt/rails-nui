//! Application state: what the user has selected, and the command that follows.

use std::fmt::Write as _;

use crate::catalog::{Group, Kind, Opt, GROUPS};
use crate::verify::Verification;

/// The value currently chosen for one option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A switch: on or off.
    Bool(bool),
    /// A value option: `None` means "leave it to Rails".
    Str(Option<String>),
}

impl Value {
    pub fn is_set(&self) -> bool {
        match self {
            Self::Bool(b) => *b,
            Self::Str(s) => s.as_ref().is_some_and(|s| !s.is_empty()),
        }
    }
}

/// Which pane of the main screen has the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Groups,
    Options,
}

/// The top-level screen being displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Main,
    Finish,
}

/// A transient dialog drawn over the current screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Overlay {
    None,
    /// Free-text entry for a `Text` option. Holds the buffer being edited.
    TextEdit { buf: String, cursor: usize },
    /// Value picker for a `Choice` option. Index 0 is always "leave unset".
    ChoicePick { index: usize },
    /// The `rails new --help` cross-check report.
    Report,
    /// The key binding reference.
    Help,
    /// Confirmation before writing to an existing rc file.
    RcConfirm { index: usize, existing: Option<String>, path: String },
    /// Confirmation before throwing away unsaved selections.
    QuitConfirm { index: usize },
}

pub struct App {
    pub screen: Screen,
    pub overlay: Overlay,
    pub pane: Pane,
    /// Highlighted group.
    pub group: usize,
    /// Highlighted option within each group, remembered per group.
    pub cursor: Vec<usize>,
    /// Current value of every option, indexed `[group][option]`.
    pub values: Vec<Vec<Value>>,
    /// Highlighted entry on the finish screen.
    pub finish_index: usize,
    /// One-line message shown in the status bar.
    pub status: Option<String>,
    pub verification: Verification,
    /// True once the user has changed something that isn't captured elsewhere.
    /// Cleared when the command is copied or saved, since it then survives
    /// quitting.
    pub dirty: bool,
    /// Set when the event loop should exit, carrying what to do on the way out.
    pub exit: Option<Exit>,
}

/// What should happen after the terminal is restored.
pub enum Exit {
    /// Quit silently.
    Quiet,
    /// Print the command and quit.
    Print,
    /// Run the command and quit with its exit status.
    Run,
}

impl App {
    pub fn new(app_path: Option<String>) -> Self {
        let mut values: Vec<Vec<Value>> = GROUPS
            .iter()
            .map(|g| {
                g.opts
                    .iter()
                    .map(|o| match o.kind {
                        Kind::Flag => Value::Bool(false),
                        Kind::Choice { .. } | Kind::Text { .. } => Value::Str(None),
                    })
                    .collect()
            })
            .collect();

        if let Some(path) = app_path {
            values[0][0] = Value::Str(Some(path));
        }

        Self {
            screen: Screen::Main,
            overlay: Overlay::None,
            pane: Pane::Options,
            group: 0,
            cursor: vec![0; GROUPS.len()],
            values,
            finish_index: 0,
            status: None,
            verification: Verification::Pending,
            dirty: false,
            exit: None,
        }
    }

    pub fn current_group(&self) -> &'static Group {
        &GROUPS[self.group]
    }

    pub fn current_index(&self) -> usize {
        self.cursor[self.group]
    }

    pub fn current_opt(&self) -> &'static Opt {
        &self.current_group().opts[self.current_index()]
    }

    pub fn current_value(&self) -> &Value {
        &self.values[self.group][self.current_index()]
    }

    pub fn set_current(&mut self, value: Value) {
        let (g, i) = (self.group, self.current_index());
        if self.values[g][i] != value {
            self.dirty = true;
        }
        self.values[g][i] = value;
    }

    /// True when quitting now would throw away work done in this session.
    pub fn has_unsaved_work(&self) -> bool {
        self.dirty && (self.selected_count() > 0 || self.app_path().is_some())
    }

    /// Record that the command has been captured outside the TUI.
    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    /// The application path, or `None` if it hasn't been filled in yet.
    pub fn app_path(&self) -> Option<&str> {
        match &self.values[0][0] {
            Value::Str(Some(s)) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    /// How many options are set, ignoring the positional argument.
    pub fn selected_count(&self) -> usize {
        self.values
            .iter()
            .zip(GROUPS)
            .flat_map(|(vals, g)| vals.iter().zip(g.opts))
            .filter(|(v, o)| !o.positional && v.is_set())
            .count()
    }

    /// Toggle a switch, or clear a value option.
    pub fn toggle_current(&mut self) {
        match (self.current_opt().kind, self.current_value().clone()) {
            (Kind::Flag, Value::Bool(b)) => self.set_current(Value::Bool(!b)),
            // Space on a value option clears it; Enter opens the editor.
            (_, Value::Str(Some(_))) => self.set_current(Value::Str(None)),
            (Kind::Choice { .. }, Value::Str(None)) => {
                self.overlay = Overlay::ChoicePick { index: 0 };
            }
            (Kind::Text { .. }, Value::Str(None)) => self.open_editor(),
            _ => {}
        }
    }

    /// Open the appropriate editor for the highlighted option.
    pub fn edit_current(&mut self) {
        match self.current_opt().kind {
            Kind::Flag => self.toggle_current(),
            Kind::Choice { .. } => {
                let index = match self.current_value() {
                    Value::Str(Some(v)) => self.choice_index_of(v),
                    _ => 0,
                };
                self.overlay = Overlay::ChoicePick { index };
            }
            Kind::Text { .. } => self.open_editor(),
        }
    }

    fn open_editor(&mut self) {
        let buf = match self.current_value() {
            Value::Str(Some(v)) => v.clone(),
            _ => String::new(),
        };
        let cursor = buf.chars().count();
        self.overlay = Overlay::TextEdit { buf, cursor };
    }

    /// Index into the picker list (1-based over values; 0 is "leave unset").
    fn choice_index_of(&self, value: &str) -> usize {
        match self.current_opt().kind {
            Kind::Choice { values, .. } => {
                values.iter().position(|v| *v == value).map_or(0, |i| i + 1)
            }
            _ => 0,
        }
    }

    /// Clear the highlighted option back to its default.
    pub fn clear_current(&mut self) {
        match self.current_opt().kind {
            Kind::Flag => self.set_current(Value::Bool(false)),
            _ => self.set_current(Value::Str(None)),
        }
    }

    /// Clear every option, keeping the app path.
    pub fn reset(&mut self) {
        let path = self.values[0][0].clone();
        self.values = Self::new(None).values;
        self.values[0][0] = path;
        self.dirty = true;
        self.status = Some("Cleared all options".into());
    }

    /// The assembled command as argv, starting with `rails`.
    pub fn command(&self) -> Vec<String> {
        let mut argv = vec!["rails".to_string(), "new".to_string()];
        if let Some(path) = self.app_path() {
            argv.push(path.to_string());
        }
        argv.extend(self.flags());
        argv
    }

    /// Just the option arguments, without `rails new APP_PATH`.
    pub fn flags(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (vals, group) in self.values.iter().zip(GROUPS) {
            for (value, opt) in vals.iter().zip(group.opts) {
                if opt.positional {
                    continue;
                }
                match value {
                    Value::Bool(true) => out.push(opt.flag.to_string()),
                    Value::Str(Some(v)) if !v.is_empty() => out.push(format!("{}={v}", opt.flag)),
                    _ => {}
                }
            }
        }
        out
    }

    /// The command as a single copy-pasteable shell line.
    pub fn command_line(&self) -> String {
        self.command().iter().map(|a| shell_quote(a)).collect::<Vec<_>>().join(" ")
    }

    /// The command wrapped across lines with trailing backslashes, for display.
    pub fn command_pretty(&self) -> String {
        let argv = self.command();
        let head_len = if self.app_path().is_some() { 3 } else { 2 };
        let (head, flags) = argv.split_at(head_len);
        let mut out = head.iter().map(|a| shell_quote(a)).collect::<Vec<_>>().join(" ");
        for flag in flags {
            let _ = write!(out, " \\\n  {}", shell_quote(flag));
        }
        out
    }
}

/// Quote an argument for POSIX shells, leaving simple ones untouched.
pub fn shell_quote(arg: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "-_=./:@+,".contains(c);
    if !arg.is_empty() && arg.chars().all(safe) {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Locate an option by flag, returning `(group, index)`.
    fn find(flag: &str) -> (usize, usize) {
        for (gi, group) in GROUPS.iter().enumerate() {
            if let Some(oi) = group.opts.iter().position(|o| o.flag == flag) {
                return (gi, oi);
            }
        }
        panic!("no such flag: {flag}");
    }

    fn set(app: &mut App, flag: &str, value: Value) {
        let (g, i) = find(flag);
        app.values[g][i] = value;
    }

    #[test]
    fn bare_app_emits_just_the_path() {
        let app = App::new(Some("blog".into()));
        assert_eq!(app.command_line(), "rails new blog");
        assert!(app.flags().is_empty());
    }

    #[test]
    fn emits_flags_in_catalog_order() {
        let mut app = App::new(Some("blog".into()));
        set(&mut app, "--skip-test", Value::Bool(true));
        set(&mut app, "--database", Value::Str(Some("postgresql".into())));
        set(&mut app, "--css", Value::Str(Some("tailwind".into())));
        assert_eq!(
            app.command(),
            ["rails", "new", "blog", "--database=postgresql", "--css=tailwind", "--skip-test"]
        );
    }

    #[test]
    fn unset_and_empty_values_are_omitted() {
        let mut app = App::new(Some("blog".into()));
        set(&mut app, "--name", Value::Str(Some(String::new())));
        set(&mut app, "--skip-git", Value::Bool(false));
        assert_eq!(app.command_line(), "rails new blog");
    }

    #[test]
    fn missing_app_path_is_left_out_of_the_command() {
        let mut app = App::new(None);
        set(&mut app, "--api", Value::Bool(true));
        assert_eq!(app.command_line(), "rails new --api");
        assert!(app.app_path().is_none());
    }

    #[test]
    fn quotes_paths_that_need_it() {
        let app = App::new(Some("my blog".into()));
        assert_eq!(app.command_line(), "rails new 'my blog'");
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
        assert_eq!(shell_quote("--database=postgresql"), "--database=postgresql");
        assert_eq!(shell_quote("~/code/blog"), "'~/code/blog'");
    }

    #[test]
    fn pretty_form_breaks_after_the_app_path() {
        let mut app = App::new(Some("blog".into()));
        set(&mut app, "--api", Value::Bool(true));
        set(&mut app, "--skip-git", Value::Bool(true));
        assert_eq!(app.command_pretty(), "rails new blog \\\n  --api \\\n  --skip-git");
    }

    #[test]
    fn selected_count_ignores_the_positional_argument() {
        let mut app = App::new(Some("blog".into()));
        assert_eq!(app.selected_count(), 0);
        set(&mut app, "--api", Value::Bool(true));
        assert_eq!(app.selected_count(), 1);
    }

    #[test]
    fn a_pristine_session_has_nothing_to_lose() {
        // Launched as `rails-new-tui blog` and left alone: quitting is free.
        let app = App::new(Some("blog".into()));
        assert!(!app.has_unsaved_work());
    }

    #[test]
    fn editing_creates_work_worth_confirming() {
        let mut app = App::new(Some("blog".into()));
        app.set_current(Value::Str(Some("blog".into())));
        assert!(!app.has_unsaved_work(), "setting a value to what it already was isn't an edit");
        app.group = find("--api").0;
        app.cursor[app.group] = find("--api").1;
        app.set_current(Value::Bool(true));
        assert!(app.has_unsaved_work());
    }

    #[test]
    fn capturing_the_command_clears_the_warning() {
        let mut app = App::new(Some("blog".into()));
        app.group = find("--api").0;
        app.cursor[app.group] = find("--api").1;
        app.set_current(Value::Bool(true));
        assert!(app.has_unsaved_work());
        app.mark_saved();
        assert!(!app.has_unsaved_work(), "copied or saved commands survive quitting");
        app.set_current(Value::Bool(false));
        assert!(app.has_unsaved_work(), "editing again puts it back at risk");
    }

    #[test]
    fn reset_clears_options_but_keeps_the_app_path() {
        let mut app = App::new(Some("blog".into()));
        set(&mut app, "--api", Value::Bool(true));
        app.reset();
        assert_eq!(app.app_path(), Some("blog"));
        assert_eq!(app.selected_count(), 0);
    }
}
