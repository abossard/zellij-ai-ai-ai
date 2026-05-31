# Targeting and Discovery

## Pane ID Model

Every pane has a stable ID in the format `terminal_N` (for terminal panes) or `plugin_N` (for plugin panes). Bare integers are treated as `terminal_N`. These IDs are stable within a session lifetime and used consistently across all `--pane-id` flags.

Tab IDs are integers, used with `--tab-id` flags. Tab positions (index in the tab bar) are separate from tab IDs — use `list-tabs --json` to see both.

## Environment Variables

Zellij sets these automatically for every process running inside a pane:

| Variable | Value | Use for |
|----------|-------|---------|
| `ZELLIJ_SESSION_NAME` | Session name string | Scoping commands to the current session with `-s` |
| `ZELLIJ_PANE_ID` | `terminal_N` or `plugin_N` | Targeting the current pane with `--pane-id` |
| `ZELLIJ` | `"0"` | Guard: am I running inside zellij? |

**Always check these before running discovery commands.** If they're set, you already know your context.

## JSON Discovery Fields

`list-panes --json --all` returns rich per-pane metadata:

| Field | Type | Use for |
|-------|------|---------|
| `id` | int | Pane ID (prefix with `terminal_` or `plugin_` based on `is_plugin`) |
| `is_plugin` | bool | Distinguishing terminal vs plugin panes |
| `is_focused` | bool | Finding the user's current focus |
| `is_floating` | bool | Understanding layout mode |
| `is_suppressed` | bool | Panes hidden behind others (e.g., in-place replacements) |
| `title` | string | Human-readable pane title |
| `terminal_command` | string/null | The command running in a terminal pane |
| `plugin_url` | string/null | The URL of a plugin pane |
| `exited` | bool | Whether the pane's process has exited |
| `exit_status` | int/null | Exit code if exited |
| `tab_id`, `tab_name`, `tab_position` | mixed | Which tab this pane belongs to |
| `pane_x`, `pane_y`, `pane_rows`, `pane_columns` | int | Geometry including borders |
| `pane_content_*` | int | Geometry excluding borders |

`list-tabs --json --all` returns per-tab metadata including `tab_id`, `name`, `position`, `active`, viewport dimensions, pane counts, swap layout state, and sync/fullscreen flags.

## Session Scoping

From outside a session, use `-s <name>` to target:
```
zellij -s <session_name> action <command> [OPTIONS]
```

From inside a session, `action` commands target the current session by default. Use `switch-session` to move to another session.

`list-sessions` shows all sessions with their status. Sessions can be `(current)`, active (no annotation), or `(EXITED - attach to resurrect)`.

## Practical Patterns

- **Find a pane by its running command**: `list-panes --json --all`, then filter by `terminal_command` field
- **Find all panes in a tab**: filter `list-panes` output by `tab_id` or `tab_name`
- **Check if a process is still running**: look at `exited` and `exit_status` fields
- **Identify floating panes**: filter by `is_floating: true`
- **Get current workspace context**: combine `current-tab-info --json` with `list-panes --json --all` filtered to that tab
