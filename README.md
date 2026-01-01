# niri-super-move

A command-line tool to move one or many windows to a workspace in the niri Wayland compositor.

## Features

- Move multiple windows by window ID, title, or app-id
- Target workspace by ID, index, or name
- Optional focus-following (disabled by default for batch operations)
- Substring matching for window titles and app-ids

## Requirements

- niri Wayland compositor (with IPC socket available)
- Rust toolchain

## Installation

### From Source

```bash
cargo install --path .
```

### Manual Build

```bash
cargo build --release
sudo cp target/release/niri-super-move /usr/local/bin/
```

## Usage

### Basic Syntax

```bash
niri-super-move [OPTIONS] <WORKSPACE>
```

### Arguments

- `<WORKSPACE>`: Target workspace (required). Can be:
  - Workspace ID (numeric)
  - Workspace index (numeric)
  - Workspace name (string)

### Options

- `-i, --id <ID>`: Window ID to move (can be specified multiple times)
- `-t, --title <PATTERN>`: Window title regex pattern (can be specified multiple times)
- `-a, --app-id <PATTERN>`: App-ID regex pattern (can be specified multiple times)
- `-f, --no-focus`: Don't follow focus after moving windows
- `-h, --help`: Print help
- `-V, --version`: Print version

At least one of `--id`, `--title`, or `--app-id` must be provided.

## Examples

### Move a window by ID to workspace 2

```bash
niri-super-move 2 --id 12345
```

### Move multiple windows by title to a named workspace

```bash
niri-super-move "main" --title "Terminal" --title "Browser" --title "Editor"
```

### Move windows using regex patterns

```bash
niri-super-move "main" --title ".*Terminal.*" --title ".*Browser.*"
```

### Move windows by app-id without following focus

```bash
niri-super-move 3 --no-focus --app-id "org.wezfurlong.wezterm" --app-id "org.mozilla.firefox"
```

### Mix IDs, titles, and app-ids

```bash
niri-super-move "code" --id 12345 --title "Terminal" --app-id "org.mozilla.firefox"
```

### Case-insensitive regex matching

```bash
# Note: Add (?i) flag for case-insensitive matching
niri-super-move "work" --title "(?i)browser"
niri-super-move "work" --app-id "(?i)firefox"
```

### Exact title match

```bash
niri-super-move "dev" --title "^Terminal$"
```

## Window Matching

- **ID**: Exact match on window ID
- **Title**: Regular expression match on window title
- **App-ID**: Regular expression match on app-id
- A window is matched if ANY of the provided criteria match
- Multiple patterns of the same type are OR'd together
- Use standard regex syntax:
  - `.*` - Match any characters (wildcard)
  - `^...$` - Exact match
  - `(?i)` - Case-insensitive matching
  - `[abc]` - Character class
  - See [Rust regex docs](https://docs.rs/regex/latest/regex/) for more

## How It Works

1. Connects to niri via IPC socket (from `$NIRI_SOCKET`)
2. Queries current window list
3. Matches windows based on provided patterns:
   - IDs are exact matches
   - Titles and app-ids use regex patterns
   - All patterns are checked, matching windows from any criteria
4. Sends `MoveWindowToWorkspace` actions for each matched window
5. Each window is moved individually with optional focus-following
6. Duplicate window matches are deduplicated

## Troubleshooting

### "Failed to connect to niri IPC socket"

Make sure niri is running and `$NIRI_SOCKET` environment variable is set. This is typically set automatically when running niri.

### "No windows matched any of the provided specs"

The provided window identifiers didn't match any open windows. Use `niri msg windows` to see current windows.

### "Error from niri: ..."

An error occurred while communicating with niri. Check niri logs for details.

## License

MIT

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.
