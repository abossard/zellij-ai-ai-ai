# zellij-ai-panel

Shared Zellij workflow panel for Claude Code and Copilot CLI sessions.

## Installer

- Install from the repo root: `./install.sh install`
- Refresh an existing install: `./install.sh update`
- Remove installed files: `./install.sh uninstall`
- Keep the injected keybind block during uninstall: `./install.sh uninstall --keep-config`
- Test the installer in isolated temp HOME directories: `bash tests/test_installer.sh`

The installer uses a release build:
- Build command: `cargo build -p zellij-ai-panel --target wasm32-wasip1 --release`
- Installed WASM: `~/.local/share/zellij-ai/zellij_ai_panel.wasm`
- Manifest: `~/.local/share/zellij-ai/manifest.json`
- Installed hooks: `~/.local/share/zellij-ai/hooks/{claude,copilot}/forward_to_zellij.sh`
- State root: `~/.config/zellij-ai/`
- Snapshot file: `~/.config/zellij-ai/snapshot.json`

## Skills installation

- Repo skills are copied from `skills/` during `./install.sh install` and `./install.sh update`.
- Claude skills install into `~/.claude/skills/<skill-name>/` when `~/.claude/` already exists.
- Codex skills install into `${CODEX_HOME:-~/.codex}/skills/<skill-name>/` when that directory already exists.
- Use `./install.sh install --skip-skills` or `./install.sh update --skip-skills` to skip skill installation entirely.
- GitHub Copilot CLI does not currently have a skills directory, so no Copilot skill install step is performed.

## Claude Code hook setup

`install.sh install` prints the JSON snippet to add to `~/.claude/settings.json`.
The command path points at the installed Claude hook:
- `~/.local/share/zellij-ai/hooks/claude/forward_to_zellij.sh`

## Hooks

- Source Claude hook bridge: `hooks/claude/forward_to_zellij.sh`
- Source Copilot hook bridge: `hooks/copilot/forward_to_zellij.sh`
- Installed hooks default `ZELLIJ_AI_PLUGIN_URL` to `file:${HOME}/.local/share/zellij-ai/zellij_ai_panel.wasm`
- Set `ZELLIJ_AI_ECHO_ONLY=1` to print the normalized payload instead of piping into Zellij
- Hook forwarding expects `ZELLIJ_PANE_ID` to be set by Zellij

## Zellij wiring

- Layout scaffold: `examples/zellij-ai-panel.kdl`
- Keybind snippet: `examples/zellij-ai-panel.keybinds.kdl`
- The installer injects a sentinel-wrapped block into `~/.config/zellij/config.kdl`
- The shortcut is `Ctrl g`, which calls `LaunchOrFocusPlugin` with `floating true` and `move_to_focused_tab true`

## Manual steps

1. Run `./install.sh install`.
2. Start a fresh session from the example layout: `zellij -n examples/zellij-ai-panel.kdl -s zellij-ai-smoke`.
3. Add the printed Claude Code JSON to `~/.claude/settings.json` if you want Claude hooks wired automatically.
4. Press `Ctrl g` once to open the panel and again to focus the existing panel.

Equivalent CLI proof for the same action:
- `zellij -s zellij-ai-smoke action launch-or-focus-plugin "file:${HOME}/.local/share/zellij-ai/zellij_ai_panel.wasm" --floating`
- Re-running that command should return the same `plugin_<id>`.

## Troubleshooting

- Missing WASM during install or update: build manually with `cargo build -p zellij-ai-panel --target wasm32-wasip1 --release`, or use `--skip-build` only when the release artifact already exists.
- Hook output not reaching Zellij: verify `ZELLIJ_PANE_ID` is set and run the installed hook with `ZELLIJ_AI_ECHO_ONLY=1`.
- Config drift: re-run `./install.sh update` to refresh the sentinel block without duplicating it.
- Need to keep the keybind while removing installed files: use `./install.sh uninstall --keep-config`.

## Test focus

- Installer tests: `tests/test_installer.sh`
- Integration tests live in `crates/zellij-ai-panel/tests/panel_flow.rs`
- Hook fixtures live in `crates/zellij-ai-panel/tests/fixtures/`
