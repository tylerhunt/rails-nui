# rails-nui

A terminal UI for building `rails new` commands. Browse every option Rails
accepts, grouped and explained, then run the command, copy it, print it, or
save the flags to your `.railsrc`.

```
╭ rails new ───────────────────────────────────────── Rails 8.1.3.1 ✓ ╮
│App path  blog   ·   3 options set                                   │
╰─────────────────────────────────────────────────────────────────────╯
╭ Groups ────────────╮╭ Database ──── Active Record and database adapters ╮
│  Application       ││▸ [=] --database            = postgresql           │
│  Presets           ││  [ ] --skip-active-record  Skip Active Record     │
│▸ Database 1        ││  [ ] --skip-solid          Skip Solid adapters    │
│  Frontend          ││                                                   │
╰────────────────────╯╰───────────────────────────────────────────────────╯
```

## Why

`rails new --help` prints 45 options in one flat wall of text. This puts them
in named groups with readable descriptions, shows what you've picked, and hands
you the finished command.

## Install

Download the archive for your platform from the
[latest release](https://github.com/tylerhunt/rails-nui/releases/latest),
then extract it somewhere on your `PATH`:

```sh
tar -xzf rails-nui-*.tar.gz -C ~/.local/bin rails-nui
```

The macOS binaries aren't notarized. If you downloaded one in a browser, clear
the quarantine flag before running it:

```sh
xattr -d com.apple.quarantine ~/.local/bin/rails-nui
```

## Build

Building from source requires a Rust toolchain (1.88+). The pinned version
lives in `.tool-versions`, so with [asdf](https://asdf-vm.com):

```sh
asdf plugin add rust && asdf install
```

Then:

```sh
cargo build --release
./target/release/rails-nui
```

For a fully static, dependency-free binary (~745 KB):

```sh
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
```

Copy the result anywhere on your `PATH`.

## Usage

```sh
rails-nui       # start with an empty app path
rails-nui blog  # pre-fill the app path
```

| Key | Action |
| --- | --- |
| `↑` `↓` / `k` `j` | Move within the focused pane |
| `←` `→` / `tab` | Switch between the group and option panes |
| `space` | Toggle a switch, or clear a value option |
| `enter` | Edit the highlighted option |
| `c` / `delete` | Clear the highlighted option |
| `p` | Jump to and edit the application path |
| `g` | Build the command and choose what to do with it |
| `v` | Show the `rails new --help` catalog check |
| `R` | Reset every option (keeps the app path) |
| `?` | Key reference |
| `esc` | Close a dialog. Never quits from the main screen |
| `q` / `ctrl-c` | Quit, after confirming if anything is set |

Nothing is applied until you press `g`. That opens the assembled command and
five choices:

- **Run it now** — leaves the TUI and runs `rails new`, streaming its output.
- **Copy to clipboard** — via `wl-copy`, `xclip`, `xsel`, or `pbcopy`, falling
  back to the OSC 52 escape so it also works over SSH.
- **Print and exit** — writes the command to stdout, for piping or pasting.
- **Save flags to rc file** — writes them to `$XDG_CONFIG_HOME/rails/railsrc`
  or `~/.railsrc`, showing you the current contents first and offering
  overwrite, append, or cancel.
- **Back to options.**

Quitting with options set asks first, and offers to take you to that menu
rather than losing them. Once the command has been copied or saved, quitting
stops asking — it's captured elsewhere by then. `ctrl-c` at the prompt always
gets you out.

## The catalog check

The option list is curated by hand — grouped, ordered, and described — rather
than scraped, so it reads well. To keep that from silently drifting away from
the Rails you actually have installed, a background thread runs
`rails new --help` at startup and diffs it against the catalog. The header
reports the outcome, and `v` shows the detail:

- **Accepted by your Rails but not offered here** — your Rails is newer, or
  has options this catalog hasn't learned yet.
- **Offered here but not accepted by your Rails** — your Rails is older, and
  those flags would be rejected.

Alias spellings (`--js` for `--javascript`, `--master` for `--main`) and Thor's
`--no-*`/`--skip-*` negation forms are recognised, so they don't show as noise.
If `rails` isn't on your `PATH` the TUI still works; it just can't check or run
anything.

## Layout

| File | Contents |
| --- | --- |
| `src/catalog.rs` | The curated option catalog: groups, flags, help text |
| `src/app.rs` | Selection state and command assembly |
| `src/ui.rs` | All rendering |
| `src/verify.rs` | The background `rails new --help` cross-check |
| `src/actions.rs` | Clipboard, `.railsrc` writing, running the generator |
| `src/main.rs` | Argument parsing, event loop, key handling |

```sh
cargo test
```

## Roadmap

See [ROADMAP.md](ROADMAP.md).

## License

Released under the [MIT License](LICENSE).
