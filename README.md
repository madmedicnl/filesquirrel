> **Status:** feature-complete. The project is in maintenance mode; CI runs on
> demand instead of on every push.

<h1 align="left"><img src="assets/logo.png" width="64" alt="filesquirrel logo" align="absmiddle" />&nbsp;filesquirrel</h1>

A terminal file manager with **a folder search that reaches the whole tree under
your home**, not just the pane you are in: press the folder-find key, type part
of a name nine levels down, press Enter — and you are there.

Run it with **`fsq`**.

![filesquirrel — default theme](examples/themes/default/screenshot.webp)

## From elio

filesquirrel is a fork of [elio](https://github.com/elio-fm/elio), MIT licensed,
© 2026 Miguel Regueiro. The layout, previews, archive and image handling, trash,
the file-chooser portal and the rest of this manual are his work. This fork
renames the program to filesquirrel with the command `fsq`, and adds one thing
of its own: **Find folder anywhere** (see [Search](#search)).

The documentation links further down still point at **elio's** site. They
describe the features this fork shares with it and apply unchanged, unless the
section says otherwise.

## Build and install

```bash
cargo build --release
install -m755 target/release/fsq ~/.local/bin/fsq
fsq shell install fish      # bash, zsh, fish, nu, pwsh
```

There is no apt, Fedora or Homebrew packaging for this fork: it is built from
this tree.

## Features

- **Three-pane layout** — Places, Files, and Preview side by side
- **Grid and list views** — switch with `v`, zoom the grid with `Ctrl++` / `Ctrl+-`
- **Keyboard and mouse navigation** — browse comfortably either way
- **Customizable places and devices** — pinned folders and auto-detected drives and mounts
- **Quick actions** — Go-to, Open With, and copy-to-clipboard
- **Trash management** — trash, restore, or permanently delete files
- **Duplicate Finder** — find and safely manage files with identical contents
- **Rich previews** — text, code, documents, archives, media, and more; see [Preview Coverage](#preview-coverage)
- **Inline images** — rendered directly in supported terminals
- **Archive management** — extract and create common archive formats
- **Fuzzy find** — find folders and files quickly
- **Zoxide jumps** — jump to frequent directories from your zoxide history
- **Kitty drag and drop** — drop files into filesquirrel and drag them out in Kitty 0.47+
- **Shell integration** — install cd-on-exit wrappers for bash, zsh, fish, Nushell, and PowerShell 7.4+
- **File chooser** — use filesquirrel as the file chooser on Linux and FreeBSD
- **Theming** — full palette and file-class control via `theme.toml`

## Image Preview Compatibility

| Terminal | Protocol | Status |
|---|---|---|
| [Kitty](https://sw.kovidgoyal.net/kitty/) | Kitty Graphics Protocol | ✓ Auto-detected |
| [Ghostty](https://ghostty.org/) | Kitty Graphics Protocol | ✓ Auto-detected |
| [Rio](https://rioterm.com/) | Kitty Graphics Protocol | ✓ Auto-detected |
| [Warp](https://www.warp.dev/) | Kitty direct-placement protocol | ✓ Auto-detected |
| [Konsole](https://konsole.kde.org/) | Kitty direct-placement protocol | ✓ Auto-detected |
| [WezTerm](https://wezfurlong.org/wezterm/) | iTerm2 Inline Protocol | ✓ Auto-detected |
| [iTerm2](https://iterm2.com/) | iTerm2 Inline Protocol | ✓ Auto-detected |
| [foot](https://codeberg.org/dnkl/foot) | Sixel | ✓ Auto-detected |
| [Windows Terminal](https://github.com/microsoft/terminal) | Sixel | ✓ Auto-detected |
| Alacritty | — | Not supported |
| Other | Kitty Graphics Protocol | Set `FSQ_IMAGE_PREVIEWS=1` to enable |

## Preview Coverage

filesquirrel previews many file types:

- Text, source code, Markdown, logs, and structured data such as JSON, YAML, TOML, CSV/TSV, and SQLite
- Documents such as PDFs, ebooks, Office files, OpenDocument files, and Apple Pages
- Images, audio, and video metadata, with inline images, covers, and thumbnails when supported
- Folders, archives, comic archives, torrents, ISO images, and other container-style files
- Fonts, binary files, and other metadata-focused previews

See the preview docs:
https://elio-fm.github.io/docs/previews/

## Optional Preview Tools

filesquirrel works out of the box. Optional tools unlock richer previews:

- `poppler` for PDFs
- `ffmpeg` / `ffprobe` for media metadata and thumbnails
- `resvg` for SVG previews
- 7-Zip for more archive types, comic archives, and RAR support

See the optional tools docs:
https://elio-fm.github.io/docs/optional-tools/

## Using filesquirrel over SSH

filesquirrel works over SSH. For the best experience, use a supported terminal and install optional tools on the remote host.

Opening files with terminal apps works normally inside SSH sessions. Desktop apps may open files on the remote host or do nothing useful.

### Saved remote servers

filesquirrel can keep SSH/SFTP servers in the sidebar without mounting them at startup. Add them to the config, press `Shift+F2`, pick a server, and filesquirrel mounts it on demand with `sshfs` and opens it. Connected servers appear under a **Remote** heading in Places. Press `Ctrl+F2`, pick a connected server, and filesquirrel unmounts it; if you were inside that mount it returns to your home directory. You can also unmount it yourself with `fusermount3 -u`.

```toml
[[places.remote]]
title = "dev"
host = "druid@example.com"
path = "/srv/app"
port = 22
icon = "󰣀"
```

`title` and `host` are required; `path` defaults to `/`, and `port` is optional. Authentication uses your SSH agent and keys, never a password prompt: make sure `ssh dev` works once (including accepting a new host key) before connecting. Requires `sshfs`, `fuse3` and `mountpoint`. See the full guide: [docs/servers.md](docs/servers.md), also available in the program as `fsq help servers`.

## Shell Integration

filesquirrel can leave your shell in the directory you were browsing when you quit:

```bash
fsq shell install
```

Restart your shell, then run `fsq` normally. Press `q` to quit and move your shell to filesquirrel's final directory, or `Q` to quit without changing directories.

See the shell integration docs for uninstall steps, supported shells, and manual setup:
https://elio-fm.github.io/docs/shell-integration/

## File Chooser

You can make filesquirrel your file chooser on Linux and FreeBSD:

```bash
fsq portal enable
```

This sets filesquirrel as the file chooser for your current desktop environment or window manager. Use `fsq portal disable` to restore the previous file chooser, or `fsq portal status` to check the current configuration.

See the file chooser docs for setup details and supported behavior:
https://elio-fm.github.io/docs/file-chooser/

## Configuration

filesquirrel reads configuration from:

| Platform | Config file |
|---|---|
| Linux / BSD | `~/.config/filesquirrel/config.toml` or `$XDG_CONFIG_HOME/filesquirrel/config.toml` |
| macOS | `~/.config/filesquirrel/config.toml` or `~/Library/Application Support/filesquirrel/config.toml` |
| Windows | `%APPDATA%\filesquirrel\config.toml` |

Use `filesquirrel --config FILE` to load configuration from a custom path instead of the default location.

See [`examples/config.toml`](examples/config.toml) for an annotated example, or the configuration docs:
https://elio-fm.github.io/docs/configuration/

## Theming

**Out of the box, filesquirrel follows your terminal's theme.** The default
palette is built from the terminal's own sixteen colours and its default
background and foreground — not one fixed RGB value — so a light terminal gets a
light file manager and a colourscheme you picked for the terminal is the one the
file manager wears. `--theme terminal` names it explicitly; `--theme default`
brings back elio's original dark palette if you prefer it.

**File-type colours follow your shell.** A directory, a symlink to one and a
broken symlink are drawn in the colours `LS_COLORS` gives them (`di=`, `ln=`,
`or=`), so they look exactly as they do in `ls` — set them with `dircolors` in
your shell profile and fsq follows. Without `LS_COLORS` they take the palette's
accent, which is the one colour you set for this program:

```toml
[palette]
accent = "ansi-magenta"   # directories, selection borders, the active place
```

Truecolor entries (`38;2;r;g;b`) are skipped on purpose: this theme promises no
fixed RGB, and the next entry along is what it takes.

Themes override filesquirrel’s defaults, so you only need to set what you want to change.

| Platform | Theme file |
|---|---|
| Linux / BSD | `~/.config/filesquirrel/theme.toml` or `$XDG_CONFIG_HOME/filesquirrel/theme.toml` |
| macOS | `~/.config/filesquirrel/theme.toml` or `~/Library/Application Support/filesquirrel/theme.toml` |
| Windows | `%APPDATA%\filesquirrel\theme.toml` |

Use `--theme FILE` to load a theme from a custom path instead of the default location.

A few example themes:

| Catppuccin Mocha | Transparent |
|---|---|
| <p align="center"><img src="examples/themes/catppuccin-mocha/screenshot.webp" alt="Catppuccin Mocha" width="440"></p> | <p align="center"><img src="examples/themes/transparent/screenshot.webp" alt="Transparent" width="440"></p> |

| Amber Dusk | Blush Light |
|---|---|
| <p align="center"><img src="examples/themes/amber-dusk/screenshot.webp" alt="Amber Dusk" width="440"></p> | <p align="center"><img src="examples/themes/blush-light/screenshot.webp" alt="Blush Light" width="440"></p> |

See [`assets/themes/default/theme.toml`](assets/themes/default/theme.toml) for the full default theme and [`examples/themes/`](examples/themes/) for all bundled themes.

Theme docs:
https://elio-fm.github.io/docs/themes/

---

<details>
<summary><strong>Controls</strong> — press <code>?</code> in filesquirrel to see current bindings, including overrides</summary>

Keys marked with `*` are configurable in `[keys]` in `config.toml`. Configurable actions accept one key, a list, or an empty list to unbind the action. See the configuration docs for full key syntax:
https://elio-fm.github.io/docs/configuration/

### Navigation

| Key | Action |
|---|---|
| `k` / `↑` `*` | Move up |
| `j` / `↓` `*` | Move down |
| `h` / `←` / `Backspace` `*` | Go to parent directory |
| `l` / `→` `*` | Enter folder |
| `Enter` `*` | Enter folder / open file or selection |
| `g` `*` | Go To menu (`g` top, `d` downloads, `h` home, `c` config folder, `t` trash; configurable in `[goto]`) |
| `Home` `*` | Jump to first item |
| `G` / `End` `*` | Jump to last item |
| `PageUp` / `PageDown` `*` | Page up / down |
| `Tab` / `Shift+Tab` `*` | Cycle places |
| `Alt+←` / `Alt+→` `*` | Back / forward in history |

### Search

| Key | Action |
|---|---|
| `f` `*` | Fuzzy-find files in the current tree |
| `F` `*` | Fuzzy-find folders in the current tree |
| `Ctrl+F` `*` | **Fuzzy-find folders anywhere under your home** — the reason this fork exists |
| `Tab` (in Fuzzy Find) | Switch files/folders without clearing your query |
| `v` | The folder as polaroids (`gallery`) — and back to the list |
| `V` | Contact sheet of this folder, in the pane (`Ctrl+Shift+S` saves it as `contact-sheet.png` here) |
| `Ctrl+P` | Show or hide the preview pane |
| `Enter` (on a result) | Jump there — a folder nine levels down is one press away |
| `Alt+D` `*` | Find duplicate files by content |
| `z` `*` | Jump with zoxide directory history |

**Find folder anywhere** (`Ctrl+F`) walks the home folder in the background and
fuzzy-matches the names of the folders under it: `.git`, `node_modules` and
`target` are skipped on the way, so it stays quick on a real home. It is the one
thing this fork adds to elio's own search, which looks inside the pane you are
in.

### File Actions

| Key | Action |
|---|---|
| `o` `*` | Open focused item or selection with the system default application |
| `O` `*` | Open With chooser |
| `!` `*` | Open shell in current folder |
| `a` `*` | Create file or folder |
| `d` / `Del` `*` | Trash; permanently delete if already in trash |
| `D` / `Shift+Del` `*` | Delete permanently |
| `r` / `F2` `*` | Rename / bulk rename |
| `R` / `Alt+F2` `*` | Rename in editor |
| `Shift+F2` `*` | Servers / SSH-SFTP picker (mount on demand) |
| `Ctrl+F2` `*` | Disconnect picker (unmount a connected server) |
| `r` `*` (in Trash) | Restore from trash |

### View

| Key | Action |
|---|---|
| `v` `*` | Toggle grid / list view |
| `Ctrl++` / `Ctrl+-` | Grid zoom in / out |
| `.` `*` | Show / hide dotfiles |
| `s` `*` | Cycle sort (Name → Modified → Size) |
| `i` / `Alt+Enter` `*` | Show item details |

### Preview

| Key | Action |
|---|---|
| `Shift+K` / `Shift+↑` `*` | Step page (PDF, comic, EPUB) or scroll preview up |
| `Shift+J` / `Shift+↓` `*` | Step page (PDF, comic, EPUB) or scroll preview down |
| `Shift+H` / `Shift+←` `*` | Scroll preview left |
| `Shift+L` / `Shift+→` `*` | Scroll preview right |
| `V` `*` | Show / hide preview pane |
| `P` `*` | Fullscreen preview |

### Selection and Clipboard

| Key | Action |
|---|---|
| `Space` `*` | Toggle selection |
| `Ctrl+A` `*` | Select all |
| `Esc` `*` | Clear selection |
| `y` `*` | Yank (copy) |
| `x` `*` | Cut |
| `p` `*` | Paste |
| `c` `*` | Open the Copy to clipboard menu |
| `Ctrl+C` `*` | Copy items to the system clipboard |
| `Ctrl+v` `*` | Paste items from the system clipboard |
| `-` `*` | Create absolute symlink from yanked items |
| `_` `*` | Create relative symlink from yanked items |

### Mouse

| Action | Description |
|---|---|
| Click | Select item |
| Double-click | Open item |
| Scroll | Scroll browser or preview |
| `Shift+Scroll` | Scroll preview sideways |

### General

| Key | Action |
|---|---|
| `?` | Open help overlay |
| `Esc` `*` | Cancel current task / close overlay |
| `q` `*` | Quit |
| `Q` `*` | Quit without changing the shell directory |

</details>

## License

[MIT](LICENSE-MIT)
