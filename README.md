# zellij-ai-panel

Shared Zellij workflow panel for Claude Code and Copilot CLI sessions.

## Build

- `cargo build -p zellij-ai-panel --target wasm32-wasip1`
- WASM artifact: `target/wasm32-wasip1/debug/zellij_ai_panel.wasm`
- Snapshot root: `~/.config/zellij-ai/`
- Snapshot file: `~/.config/zellij-ai/snapshot.json`
- Hook forwarding expects `ZELLIJ_PANE_ID` to be set by Zellij.

## Hooks

- Claude hook bridge: `hooks/claude/forward_to_zellij.sh`
- Copilot hook bridge: `hooks/copilot/forward_to_zellij.sh`
- Set `ZELLIJ_AI_PLUGIN_URL=file:/absolute/path/to/zellij_ai_panel.wasm` when the artifact is not in the default repo build path.
- Set `ZELLIJ_AI_ECHO_ONLY=1` to print the normalized payload instead of piping into Zellij.

## Zellij wiring

- Layout scaffold: `examples/zellij-ai-panel.kdl`
- Keybind snippet: `examples/zellij-ai-panel.keybinds.kdl`
- Replace `file:/ABSOLUTE/PATH/TO/.../zellij_ai_panel.wasm` in the keybind snippet before copying it into `~/.config/zellij/config.kdl`.
- The documented shortcut is `Ctrl g`, which calls `LaunchOrFocusPlugin` with `floating true` and `move_to_focused_tab true`.

## Smoke test

1. Build the plugin: `cargo build -p zellij-ai-panel --target wasm32-wasip1`
2. Start a fresh session from the example layout: `zellij -n examples/zellij-ai-panel.kdl -s zellij-ai-smoke`
3. Install the keybind snippet in `~/.config/zellij/config.kdl`, replacing the placeholder path with the built WASM file.
4. Press `Ctrl g` once to open the panel and again to focus the existing panel.
5. Equivalent CLI proof for the same action:
   - `zellij -s zellij-ai-smoke action launch-or-focus-plugin "file:/absolute/path/to/zellij_ai_panel.wasm" --floating`
   - Re-running that command should return the same `plugin_<id>`.
6. Confirm the panel exists: `zellij -s zellij-ai-smoke action list-panes --json | jq '.[] | select(.plugin_url != null)'`

## Test focus

- Integration tests live in `crates/zellij-ai-panel/tests/panel_flow.rs`.
- Hook fixtures live in `crates/zellij-ai-panel/tests/fixtures/`.
