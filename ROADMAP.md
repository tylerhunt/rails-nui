# Roadmap

Possible future improvements, roughly in the order they'd pay off.

## Live command preview

An always-visible pane showing the exact `rails new` command as options are
toggled, rather than only on the finish screen (`g`).

The command text is already assembled on demand by `App::command_pretty`, so
this is mostly a layout question: the main screen currently spends five rows on
the option description box, and a preview needs somewhere to live without
squeezing the option list on short terminals. Options worth weighing:

- A collapsible bottom strip, toggled with a key and remembered between runs.
- A single truncated line in the header, expanding to the full wrapped command
  only when it fits.
- Replacing the description box with a tabbed pane (description / preview).

## Presets

Named bundles of options, applied in one keystroke.

Built-in candidates: **API only** (`--api --skip-*`), **minimal**, **full-stack
Tailwind** (`--css=tailwind`), **Postgres + esbuild**, **no frontend**. Plus
user-defined presets saved to `$XDG_CONFIG_HOME/rails-new-tui/presets.toml` —
"save current selection as…" and a picker to load one.

Two design questions to settle first:

- Does applying a preset replace the current selection or merge into it?
- Should a preset store the app path, or only flags? (Only flags, probably.)

Serialising presets means a config format. `Value` is a small enum, so a
hand-rolled `flag=value` line format would avoid pulling in `serde` and keep
the binary small — worth trying before reaching for a dependency.

## .railsrc awareness

Read the existing `$XDG_CONFIG_HOME/rails/railsrc` (or `~/.railsrc`) at startup,
pre-select the options it contains, and mark them visually as coming from the rc
file rather than from this session.

`actions::read_railsrc` already reads the file, and the save path already
writes it; what's missing is parsing it back into `Value`s and a third marker
state in `ui::option_line` (something like `[r]`) so it's obvious which flags
you'd get anyway.

This matters more than it first looks: right now the finish screen shows the
command you typed, not the command Rails will actually run, because `rails new`
silently prepends whatever is in the rc file. A "what Rails will really do"
view would close that gap — and `--no-rc` is already in the catalog for when
you want to opt out.

## Conflict and implication handling

Rails options interact, and the TUI currently lets you build combinations that
are contradictory or redundant:

- `--api` makes the CSS, Hotwire, and asset pipeline choices meaningless.
- `--minimal` implies a long list of `--skip-*` flags.
- `--skip-active-record` makes `--database` a no-op.
- `--skip-javascript` implies no Hotwire and no JS bundler.

Worth modelling as data on `Opt` — something like `implies: &[&str]` and
`disabled_by: &[&str]` — so the UI can grey out irrelevant rows, auto-check
implied ones, and explain why in the description box. Keep the derived state
separate from the user's own selections so that un-setting `--api` restores
what they had picked before, rather than leaving the implied flags behind.

The catalog check in `src/verify.rs` can't validate any of this, since
`rails new --help` says nothing about how options relate — so these rules would
be hand-maintained, and worth covering with tests.

## Smaller ideas

- **Filter/search** (`/`) across all groups at once, for when you know the flag
  name but not which group it's in.
- **Version targeting** — `rails _7.2.2_ new …` for generating against an older
  Rails, with the catalog check run against that version.
- **Remember the last selection** between runs, behind a flag.
- **Shell completion** and a `--print` non-interactive mode, so the same catalog
  can drive scripted use.
- **Release builds** for macOS and Windows; the code is portable but only
  Linux/musl has been exercised.
