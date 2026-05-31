# Workspace Orchestration

## Session Lifecycle

Sessions are the outermost boundary. Key concepts:

- **Active session**: running, accepting connections
- **Exited session**: process ended, but state preserved — `attach` to resurrect
- **Named sessions**: use `-s <name>` when creating; otherwise zellij auto-generates names
- **Background creation**: `attach --create-background <name>` creates a session without attaching

### Session workflow patterns

**Create and work**: start a named session with a layout, do work, detach when done.

**Switch between sessions**: from inside zellij, `action switch-session <name>` moves the client. Options allow targeting a specific tab position or pane when switching.

**Clean up**: `kill-session` stops a running session. `delete-session` removes saved state. `delete-session --force` does both. Use `kill-all-sessions` or `delete-all-sessions` for bulk cleanup.

## Tab Lifecycle

Tabs are workspace units within a session. Each tab has its own pane layout.

### Creating tabs
- `new-tab` creates an empty tab or one from a layout
- Use `--name` to label the tab for later targeting with `go-to-tab-name`
- Use `--layout` or `--layout-string` to start with a specific pane arrangement

### Navigating tabs
- By name: `go-to-tab-name <name>` — add `--create` to create if missing
- By position: `go-to-tab <index>` (1-based)
- By ID: `go-to-tab-by-id <id>` (stable across reorders)
- Relative: `go-to-next-tab`, `go-to-previous-tab`

### Managing tabs
- Rename: `rename-tab` (focused) or `rename-tab-by-id <id> <name>` (targeted)
- Move: `move-tab` with direction
- Close: `close-tab` (focused) or `close-tab-by-id <id>` (targeted)

## Pane Lifecycle

Panes hold the actual terminal processes or plugins.

### Creating panes
Two approaches:
1. **`action new-pane`** — creates a pane within the current session, optionally running a command
2. **`zellij run`** — top-level command that creates a pane and runs a command; returns the pane ID

Key placement options: `--direction` (right, down, left, up), `--floating`, `--in-place` (replaces current pane, suspending it).

### Pane geometry (floating only)
Floating panes accept `--x`, `--y`, `--width`, `--height` — values can be bare integers (cells) or percentages.

### Pane lifecycle flags
- `--close-on-exit` — auto-close when command finishes
- `--start-suspended` — pane waits for Enter before running
- `--blocking` — block the caller until pane closes
- `--block-until-exit` — block until command exits (pane may stay open)

## Layout Management

### Capturing layouts
`dump-layout` outputs the current tab's layout as KDL. Use this to snapshot a working arrangement for reuse.

### Applying layouts
- At session start: `zellij --layout <path_or_name>` or `--layout-string <kdl>`
- On existing tab: `action override-layout <path>` or `--layout-string <kdl>`
- New tab with layout: `action new-tab --layout <path>`

### Swap layouts
Tabs can have multiple swap layouts defined. `next-swap-layout` and `previous-swap-layout` cycle through them. `toggle-active-sync-tab` toggles broadcasting input to all panes in the tab.

## Plugin IPC Patterns

### Plugin lifecycle
- **`plugin <url>`** — opens a plugin pane (always creates new)
- **`launch-or-focus-plugin <url>`** — idempotent: creates if missing, focuses if exists (preferred for automation)
- **`start-or-reload-plugin <url>`** — starts or hot-reloads from source (for development)

Plugin URLs follow the format: `zellij:<builtin>`, `file:<path>`, or `http(s)://<url>`.

### Pipe IPC
Plugins can listen for named pipes. `pipe` (top-level) or `action pipe` sends payloads:

- `--name <channel>` — the pipe name the plugin listens on
- `--plugin <url>` — target a specific plugin (otherwise broadcasts to all listeners)
- `--plugin-configuration <config>` — distinguish plugin instances with different configs
- Payload goes after `--` as a positional argument, or via stdin

**Pattern**: use stable `--name` values as channels, JSON payloads for structured data, and `--plugin` for targeted delivery.

## Orchestration Anti-Patterns

- **Creating duplicate plugin panes**: use `launch-or-focus-plugin` instead of `plugin` for idempotency
- **Excessive tab/pane creation**: inspect existing topology first, reuse when possible
- **Focus thrashing**: don't rapidly switch tabs/panes — plan your workspace layout up front
- **Layout override without checkpoint**: always `dump-layout` before `override-layout` so you can restore
- **Ignoring exit status**: check `list-panes --json` for `exited` and `exit_status` before interacting with a pane
