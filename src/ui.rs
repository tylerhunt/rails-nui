//! All rendering. Nothing here mutates state.

use ratatui::layout::{Alignment, Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{App, Overlay, Pane, Screen, Value};
use crate::catalog::{Kind, Opt, GROUPS};
use crate::verify::Verification;

const ACCENT: Color = Color::Rgb(204, 0, 0); // Rails red.
const ON: Color = Color::Green;

/// The finish screen's menu, in order.
pub const FINISH_ITEMS: &[(&str, &str)] = &[
    ("Run it now", "Leave the TUI and run the command, streaming its output"),
    ("Copy to clipboard", "Copy the command as a single shell line"),
    ("Print and exit", "Write the command to stdout and quit"),
    ("Save flags to rc file", "Write the flags to your .railsrc so they apply to every `rails new`"),
    ("Back to options", "Return to the option picker"),
];

pub fn draw(frame: &mut Frame, app: &App) {
    match app.screen {
        Screen::Main => draw_main(frame, app),
        Screen::Finish => draw_finish(frame, app),
    }
    match &app.overlay {
        Overlay::None => {}
        Overlay::TextEdit { buf, cursor } => draw_text_edit(frame, app, buf, *cursor),
        Overlay::ChoicePick { index } => draw_choice_pick(frame, app, *index),
        Overlay::Report => draw_report(frame, app),
        Overlay::Help => draw_help(frame),
        Overlay::RcConfirm { index, existing, path } => {
            draw_rc_confirm(frame, *index, existing.as_deref(), path)
        }
        Overlay::QuitConfirm { index } => draw_quit_confirm(frame, app, *index),
    }
}

// ---------------------------------------------------------------- main screen

fn draw_main(frame: &mut Frame, app: &App) {
    let [header, body, detail, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(6),
        Constraint::Length(5),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    draw_header(frame, app, header);

    let [groups, options] =
        Layout::horizontal([Constraint::Length(22), Constraint::Min(20)]).areas(body);
    draw_groups(frame, app, groups);
    draw_options(frame, app, options);
    draw_detail(frame, app, detail);
    draw_footer(frame, app, footer);
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let path = app.app_path();
    let path_span = match path {
        Some(p) => Span::styled(p.to_string(), Style::new().fg(ON).bold()),
        None => Span::styled("<not set — press p>", Style::new().dim().italic()),
    };

    let count = app.selected_count();
    let summary = match count {
        0 => "defaults only".to_string(),
        1 => "1 option set".to_string(),
        n => format!("{n} options set"),
    };

    let line = Line::from(vec![
        Span::styled("App path  ", Style::new().dim()),
        path_span,
        Span::styled(format!("   ·   {summary}"), Style::new().dim()),
    ]);

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .title(Span::styled(" rails new ", Style::new().fg(ACCENT).bold()))
        .title_top(Line::from(verification_span(&app.verification)).right_aligned());
    frame.render_widget(Paragraph::new(line).block(block), area);
}

fn verification_span(verification: &Verification) -> Span<'static> {
    match verification {
        Verification::Pending => Span::styled(" checking rails… ", Style::new().dim()),
        Verification::Unavailable(msg) => {
            Span::styled(format!(" rails unavailable: {msg} "), Style::new().fg(Color::Yellow))
        }
        Verification::Done(report) if report.is_clean() => Span::styled(
            format!(" Rails {} ✓ ", report.version),
            Style::new().fg(ON),
        ),
        Verification::Done(report) => Span::styled(
            format!(" Rails {} — {} option(s) differ, press v ", report.version,
                    report.unknown.len() + report.stale.len()),
            Style::new().fg(Color::Yellow),
        ),
    }
}

fn draw_groups(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.pane == Pane::Groups;
    let items: Vec<ListItem> = GROUPS
        .iter()
        .enumerate()
        .map(|(gi, group)| {
            let set = app.values[gi]
                .iter()
                .zip(group.opts)
                .filter(|(v, o): &(&Value, &Opt)| !o.positional && v.is_set())
                .count();
            let badge = if set > 0 {
                Span::styled(format!(" {set}"), Style::new().fg(ON))
            } else {
                Span::raw("")
            };
            ListItem::new(Line::from(vec![Span::raw(group.name), badge]))
        })
        .collect();

    let list = List::new(items)
        .block(pane_block("Groups", focused))
        .highlight_symbol("▸ ")
        .highlight_style(highlight_style(focused));

    let mut state = ListState::default().with_selected(Some(app.group));
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_options(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.pane == Pane::Options;
    let group = app.current_group();
    let name_width = group.opts.iter().map(|o| flag_name(o).len()).max().unwrap_or(10).max(12);

    let items: Vec<ListItem> = group
        .opts
        .iter()
        .zip(&app.values[app.group])
        .map(|(opt, value)| ListItem::new(option_line(opt, value, name_width)))
        .collect();

    let block = pane_block(group.name, focused)
        .title_top(Line::from(Span::styled(format!(" {} ", group.blurb), Style::new().dim())).right_aligned());
    let list = List::new(items)
        .block(block)
        .highlight_symbol("▸ ")
        .highlight_style(highlight_style(focused));

    let mut state = ListState::default().with_selected(Some(app.current_index()));
    frame.render_stateful_widget(list, area, &mut state);
}

/// One row of the options pane: marker, flag name, then value or label.
fn option_line<'a>(opt: &'a Opt, value: &'a Value, name_width: usize) -> Line<'a> {
    let set = value.is_set();
    let marker = match (opt.kind, set) {
        (Kind::Flag, true) => Span::styled("[x] ", Style::new().fg(ON).bold()),
        (_, true) => Span::styled("[=] ", Style::new().fg(ON).bold()),
        (_, false) => Span::styled("[ ] ", Style::new().dim()),
    };

    let name_style = if set { Style::new().fg(ON) } else { Style::new() };
    let name = Span::styled(format!("{:<name_width$}  ", flag_name(opt)), name_style);

    let tail = match (&opt.kind, value) {
        (Kind::Flag, _) => Span::styled(opt.label, Style::new().dim()),
        (_, Value::Str(Some(v))) if !v.is_empty() => {
            Span::styled(format!("= {v}"), Style::new().fg(ON).bold())
        }
        (Kind::Choice { default: Some(d), .. }, _) => {
            Span::styled(format!("= {d}  (Rails default)"), Style::new().dim())
        }
        (Kind::Choice { default: None, .. }, _) => Span::styled("= none", Style::new().dim()),
        (Kind::Text { placeholder }, _) => {
            Span::styled(format!("= <{placeholder}>"), Style::new().dim())
        }
    };

    Line::from(vec![marker, name, tail])
}

fn flag_name(opt: &Opt) -> &str {
    if opt.positional {
        opt.label
    } else {
        opt.flag
    }
}

fn draw_detail(frame: &mut Frame, app: &App, area: Rect) {
    let opt = app.current_opt();
    let mut lines = vec![Line::from(Span::styled(opt.help, Style::new()))];

    let mut meta: Vec<Span> = Vec::new();
    if let Some(short) = opt.short {
        meta.push(Span::styled(format!("short: {short}"), Style::new().dim()));
    }
    if let Kind::Choice { values, .. } = opt.kind {
        if !meta.is_empty() {
            meta.push(Span::styled("  ·  ", Style::new().dim()));
        }
        meta.push(Span::styled(format!("values: {}", values.join(", ")), Style::new().dim()));
    }
    if !meta.is_empty() {
        lines.push(Line::from(meta));
    }

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().dim())
        .title(Span::styled(format!(" {} ", opt.label), Style::new().bold()));
    frame.render_widget(
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: true }).block(block),
        area,
    );
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let line = match &app.status {
        Some(msg) => Line::from(Span::styled(format!(" {msg}"), Style::new().fg(ON))),
        None => keys(&[
            ("↑↓", "move"),
            ("tab", "pane"),
            ("space", "toggle"),
            ("enter", "edit"),
            ("p", "app path"),
            ("g", "run / copy / save"),
            ("?", "help"),
            ("q", "quit"),
        ]),
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn keys(pairs: &[(&'static str, &'static str)]) -> Line<'static> {
    let mut spans = Vec::new();
    for (i, (key, label)) in pairs.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ·", Style::new().dim()));
        }
        spans.push(Span::styled(format!(" {key} "), Style::new().fg(ACCENT).bold()));
        spans.push(Span::styled(*label, Style::new().dim()));
    }
    Line::from(spans)
}

// -------------------------------------------------------------- finish screen

fn draw_finish(frame: &mut Frame, app: &App) {
    let command = app.command_pretty();
    let command_height = command.lines().count().min(12) as u16 + 2;

    let [heading, cmd, menu, detail, _filler, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(command_height),
        Constraint::Length(FINISH_ITEMS.len() as u16 + 2),
        Constraint::Length(4),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(" Your command", Style::new().fg(ACCENT).bold()))),
        heading,
    );

    let cmd_block = Block::bordered().border_type(BorderType::Rounded).border_style(
        if app.app_path().is_some() { Style::new().fg(ON) } else { Style::new().fg(Color::Yellow) },
    );
    frame.render_widget(Paragraph::new(command).block(cmd_block), cmd);

    let items: Vec<ListItem> = FINISH_ITEMS
        .iter()
        .enumerate()
        .map(|(i, (label, _))| {
            let disabled = app.app_path().is_none() && matches!(i, 0..=2);
            let style = if disabled { Style::new().dim().crossed_out() } else { Style::new() };
            ListItem::new(Line::from(Span::styled(*label, style)))
        })
        .collect();

    let list = List::new(items)
        .block(pane_block("What next?", true))
        .highlight_symbol("▸ ")
        .highlight_style(highlight_style(true));
    let mut state = ListState::default().with_selected(Some(app.finish_index));
    frame.render_stateful_widget(list, menu, &mut state);

    let mut lines = vec![Line::from(FINISH_ITEMS[app.finish_index].1)];
    if app.app_path().is_none() {
        lines.push(Line::from(Span::styled(
            "No app path set — press Esc, then p, to name the application.",
            Style::new().fg(Color::Yellow),
        )));
    }
    frame.render_widget(
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: true }).block(
            Block::bordered().border_type(BorderType::Rounded).border_style(Style::new().dim()),
        ),
        detail,
    );

    let line = match &app.status {
        Some(msg) => Line::from(Span::styled(format!(" {msg}"), Style::new().fg(ON))),
        None => keys(&[("↑↓", "move"), ("enter", "select"), ("esc", "back"), ("q", "quit")]),
    };
    frame.render_widget(Paragraph::new(line), footer);
}

// ------------------------------------------------------------------ overlays

fn draw_text_edit(frame: &mut Frame, app: &App, buf: &str, cursor: usize) {
    let opt = app.current_opt();
    let area = centered(frame.area(), 64, 7);
    frame.render_widget(Clear, area);

    let mut spans = Vec::new();
    for (i, ch) in buf.chars().enumerate() {
        let style = if i == cursor { Style::new().reversed() } else { Style::new() };
        spans.push(Span::styled(ch.to_string(), style));
    }
    if cursor >= buf.chars().count() {
        spans.push(Span::styled(" ", Style::new().reversed()));
    }

    let placeholder = match opt.kind {
        Kind::Text { placeholder } => placeholder,
        _ => "value",
    };
    let text = Text::from(vec![
        Line::from(Span::styled(format!("<{placeholder}>"), Style::new().dim())),
        Line::from(spans),
        Line::from(""),
        keys(&[("enter", "save"), ("esc", "cancel")]),
    ]);

    frame.render_widget(Paragraph::new(text).block(overlay_block(opt.label)), area);
}

fn draw_choice_pick(frame: &mut Frame, app: &App, index: usize) {
    let opt = app.current_opt();
    let Kind::Choice { values, default } = opt.kind else { return };

    let unset_label = match default {
        Some(d) => format!("leave unset  (Rails uses {d})"),
        None => "leave unset".to_string(),
    };
    let mut items = vec![ListItem::new(Line::from(Span::styled(unset_label, Style::new().dim())))];
    items.extend(values.iter().map(|v| {
        let suffix = if Some(*v) == default { "  (default)" } else { "" };
        ListItem::new(Line::from(vec![
            Span::raw(*v),
            Span::styled(suffix, Style::new().dim()),
        ]))
    }));

    let height = items.len() as u16 + 4;
    let area = centered(frame.area(), 52, height);
    frame.render_widget(Clear, area);

    let [list_area, hint_area] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner(area, opt.label));

    frame.render_widget(overlay_block(opt.label), area);
    let list = List::new(items).highlight_symbol("▸ ").highlight_style(highlight_style(true));
    let mut state = ListState::default().with_selected(Some(index));
    frame.render_stateful_widget(list, list_area, &mut state);
    frame.render_widget(
        Paragraph::new(keys(&[("enter", "choose"), ("esc", "cancel")])),
        hint_area,
    );
}

fn draw_report(frame: &mut Frame, app: &App) {
    let mut lines: Vec<Line> = Vec::new();
    match &app.verification {
        Verification::Pending => lines.push(Line::from("Still checking `rails new --help`…")),
        Verification::Unavailable(msg) => {
            lines.push(Line::from(Span::styled(msg.clone(), Style::new().fg(Color::Yellow))));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "The command can still be built and copied; it just can't be checked or run here.",
                Style::new().dim(),
            )));
        }
        Verification::Done(report) => {
            lines.push(Line::from(vec![
                Span::styled("Installed Rails: ", Style::new().dim()),
                Span::styled(report.version.clone(), Style::new().bold()),
            ]));
            lines.push(Line::from(""));
            if report.is_clean() {
                lines.push(Line::from(Span::styled(
                    "Every option this TUI offers matches `rails new --help`, and nothing is missing.",
                    Style::new().fg(ON),
                )));
            }
            if !report.unknown.is_empty() {
                lines.push(Line::from(Span::styled(
                    "Accepted by your Rails but not offered here:",
                    Style::new().fg(Color::Yellow).bold(),
                )));
                for flag in &report.unknown {
                    lines.push(Line::from(format!("  {flag}")));
                }
                lines.push(Line::from(""));
            }
            if !report.stale.is_empty() {
                lines.push(Line::from(Span::styled(
                    "Offered here but not accepted by your Rails:",
                    Style::new().fg(Color::Yellow).bold(),
                )));
                for flag in &report.stale {
                    lines.push(Line::from(format!("  {flag}")));
                }
            }
        }
    }
    lines.push(Line::from(""));
    lines.push(keys(&[("esc", "close")]));

    let area = centered(frame.area(), 72, (lines.len() as u16 + 2).min(frame.area().height));
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }).block(overlay_block("Catalog check")),
        area,
    );
}

fn draw_help(frame: &mut Frame) {
    const BINDINGS: &[(&str, &str)] = &[
        ("↑ ↓ / k j", "Move within the focused pane"),
        ("← → / tab", "Switch between the group and option panes"),
        ("space", "Toggle a switch, or clear a value option"),
        ("enter", "Edit the highlighted option"),
        ("c / delete", "Clear the highlighted option"),
        ("p", "Jump to and edit the application path"),
        ("g", "Build the command and choose what to do with it"),
        ("v", "Show the `rails new --help` catalog check"),
        ("R", "Reset every option (keeps the app path)"),
        ("?", "This help"),
        ("esc", "Close a dialog; never quits from the main screen"),
        ("q / ctrl-c", "Quit, after confirming if anything is set"),
    ];

    let mut lines: Vec<Line> = BINDINGS
        .iter()
        .map(|(key, desc)| {
            Line::from(vec![
                Span::styled(format!("  {key:<12}"), Style::new().fg(ACCENT).bold()),
                Span::raw(*desc),
            ])
        })
        .collect();
    lines.push(Line::from(""));
    lines.push(keys(&[("esc", "close")]));

    let area = centered(frame.area(), 66, lines.len() as u16 + 2);
    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(Text::from(lines)).block(overlay_block("Keys")), area);
}

/// The rc-file confirmation menu, in order.
pub const RC_ITEMS: &[&str] = &["Overwrite", "Append", "Cancel"];

fn draw_rc_confirm(frame: &mut Frame, index: usize, existing: Option<&str>, path: &str) {
    let mut lines = vec![
        Line::from(vec![
            Span::styled("File: ", Style::new().dim()),
            Span::styled(path.to_string(), Style::new().bold()),
        ]),
        Line::from(""),
    ];

    match existing {
        None => lines.push(Line::from(Span::styled(
            "This file doesn't exist yet; it will be created.",
            Style::new().dim(),
        ))),
        Some(content) if content.trim().is_empty() => {
            lines.push(Line::from(Span::styled("The file is currently empty.", Style::new().dim())))
        }
        Some(content) => {
            lines.push(Line::from(Span::styled("Current contents:", Style::new().dim())));
            for line in content.lines().take(8) {
                lines.push(Line::from(Span::styled(format!("  {line}"), Style::new().dim())));
            }
            let extra = content.lines().count().saturating_sub(8);
            if extra > 0 {
                lines.push(Line::from(Span::styled(
                    format!("  … {extra} more line(s)"),
                    Style::new().dim(),
                )));
            }
        }
    }
    lines.push(Line::from(""));

    lines.push(choice_row(RC_ITEMS, index));
    lines.push(Line::from(""));
    lines.push(keys(&[("← →", "choose"), ("enter", "confirm"), ("esc", "cancel")]));

    let area = centered(frame.area(), 72, lines.len() as u16 + 2);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .wrap(Wrap { trim: false })
            .block(overlay_block("Save flags to rc file")),
        area,
    );
}

/// The quit-confirmation menu, in order.
pub const QUIT_ITEMS: &[&str] = &["Go to run / copy / save", "Discard and quit", "Cancel"];

fn draw_quit_confirm(frame: &mut Frame, app: &App, index: usize) {
    let count = app.selected_count();
    let what = match (count, app.app_path()) {
        (0, Some(path)) => format!("The app path \"{path}\" would be discarded."),
        (1, _) => "1 option is set. Quitting now discards it.".to_string(),
        (n, _) => format!("{n} options are set. Quitting now discards them."),
    };

    let lines = vec![
        Line::from(Span::styled(what, Style::new().fg(Color::Yellow))),
        Line::from(""),
        Line::from(Span::styled(
            "Nothing has been run, copied, or saved yet — press g at any time to do that.",
            Style::new().dim(),
        )),
        Line::from(""),
        choice_row(QUIT_ITEMS, index),
        Line::from(""),
        keys(&[("← →", "choose"), ("enter", "confirm"), ("esc", "keep editing")]),
    ];

    let area = centered(frame.area(), 72, lines.len() as u16 + 2);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: false }).block(overlay_block("Quit?")),
        area,
    );
}

// ------------------------------------------------------------------- helpers

/// A horizontal row of choices with the selected one highlighted.
fn choice_row(items: &[&str], index: usize) -> Line<'static> {
    let mut spans = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let style = if i == index {
            Style::new().fg(ACCENT).add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::new()
        };
        spans.push(Span::styled(format!(" {item} "), style));
        spans.push(Span::raw("  "));
    }
    Line::from(spans)
}

fn pane_block(title: &str, focused: bool) -> Block<'_> {
    let border = if focused { Style::new().fg(ACCENT) } else { Style::new().dim() };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border)
        .title(Span::styled(format!(" {title} "), Style::new().bold()))
}

fn overlay_block(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(ACCENT))
        .title(Span::styled(format!(" {title} "), Style::new().bold()))
        .title_alignment(Alignment::Left)
}

/// The drawable area inside an overlay block.
fn inner(area: Rect, title: &str) -> Rect {
    overlay_block(title).inner(area)
}

fn highlight_style(focused: bool) -> Style {
    if focused {
        Style::new().add_modifier(Modifier::BOLD).bg(Color::Rgb(40, 40, 48))
    } else {
        Style::new().add_modifier(Modifier::DIM)
    }
}

/// Centre a fixed-size box in `area`, clamped to fit.
fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    let [row] = Layout::vertical([Constraint::Length(height)]).flex(Flex::Center).areas(area);
    let [cell] = Layout::horizontal([Constraint::Length(width)]).flex(Flex::Center).areas(row);
    cell
}
