# Screen I/O Patterns

## Reading: dump-screen vs subscribe

| Aspect | `dump-screen` | `subscribe` |
|--------|--------------|-------------|
| Mode | Point-in-time snapshot | Continuous stream |
| Lifecycle | Returns immediately | Runs until killed |
| Output | Viewport (or viewport + scrollback with `--full`) | Render update events |
| Format | Plain text or ANSI (`--ansi`) | Raw or JSON (`--format`) |
| Multi-pane | One pane per call | Multiple `--pane-id` values |
| Best for | Checking status, parsing output, checkpointing | Watching builds, monitoring logs, reacting to changes |

### When to use dump-screen
- Before sending a command: read the prompt to verify the shell is ready
- After sending a command: check if it completed and parse the output
- Before destructive operations: checkpoint the pane content for recovery
- One-shot inspection: "what's on screen right now?"

### When to use subscribe
- Monitoring a long-running build or test suite
- Waiting for a specific output pattern (e.g., "Server started on port 8080")
- Streaming logs from multiple panes simultaneously

### Key flags for dump-screen
- `--pane-id <ID>` — target a specific pane (without this, dumps the focused pane)
- `--full` — include scrollback buffer, not just visible viewport
- `--ansi` — preserve ANSI escape codes (colors, cursor positioning)
- `--path <PATH>` — write to file instead of stdout

### Key flags for subscribe
- `--pane-id <ID>...` — one or more panes to watch (required)
- `--format raw|json` — output format (default: raw)
- `--scrollback [N]` — include scrollback in initial delivery; bare flag = all, with N = last N lines
- `--ansi` — preserve ANSI styling

## Writing: Choosing the Right Primitive

The four write primitives serve different layers of terminal input:

### write-chars
**What it does**: types literal characters into the terminal as if the user typed them one by one.
**When to use**: entering shell commands, typing text into prompts, filling form fields in TUI apps.
**Important**: does NOT press Enter. Follow with `send-keys Enter` to execute.

### send-keys
**What it does**: sends keyboard events (key names, modifiers, special keys).
**When to use**: pressing Enter, Ctrl+C, arrow keys, function keys, keyboard shortcuts.
**Key syntax**: space-separated key names — `Enter`, `Ctrl c`, `Alt Shift b`, `F1`, `Up`, `Down`, `Left`, `Right`, `Tab`, `Esc`.

### paste
**What it does**: sends text using bracketed paste mode (`\e[200~...\e[201~`).
**When to use**: multiline text where you don't want the shell to execute line-by-line. Programs that detect paste mode (modern shells, editors) treat the entire payload as a single paste event.

### write
**What it does**: sends raw bytes to the terminal.
**When to use**: sending exact byte sequences or ANSI escape codes that the other primitives can't express. This is the lowest-level primitive.

## The Read-Decide-Act Pattern

The fundamental workflow for autonomous terminal interaction:

```
┌─────────┐     ┌─────────┐     ┌──────────┐     ┌─────────┐     ┌──────────┐
│  READ   │────▶│  PARSE  │────▶│  DECIDE  │────▶│   ACT   │────▶│  VERIFY  │
│dump-screen│   │extract  │     │what next? │     │write-chars│   │dump-screen│
│         │     │meaning  │     │          │     │send-keys │    │again     │
└─────────┘     └─────────┘     └──────────┘     └─────────┘     └──────────┘
```

1. **Read**: `dump-screen --pane-id <ID> --full`
2. **Parse**: extract the relevant signal (last line of output, error messages, prompt state)
3. **Decide**: based on what you read, determine the next action
4. **Act**: send the appropriate input to the pane
5. **Verify**: read again to confirm the action succeeded

Always verify. Terminal interactions are asynchronous — the pane may not have processed your input yet. Add a brief delay or re-read until you see the expected output.

## Common Pitfalls

- **Forgetting Enter after write-chars**: the text appears but nothing executes
- **Sending to the wrong pane**: always verify pane ID before writing
- **Parsing ANSI output as plain text**: ANSI escape codes make string matching unreliable; use `--ansi` only when you need styling info
- **Not waiting for prompt**: after a command finishes, check for the shell prompt before sending the next command
- **Using write-chars for special keys**: `write-chars "Ctrl c"` types the literal text "Ctrl c" — use `send-keys Ctrl c` instead
