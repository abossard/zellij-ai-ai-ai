#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"

fail() {
    echo "not ok - $*" >&2
    exit 1
}

pass() {
    echo "ok - $*"
}

assert_file_exists() {
    local path="$1"
    [[ -f "$path" ]] || fail "expected file to exist: $path"
}

assert_dir_missing() {
    local path="$1"
    [[ ! -d "$path" ]] || fail "expected directory to be removed: $path"
}

assert_contains() {
    local path="$1"
    local needle="$2"
    grep -F -- "$needle" "$path" >/dev/null || fail "expected '$needle' in $path"
}

assert_not_contains() {
    local path="$1"
    local needle="$2"
    if grep -F -- "$needle" "$path" >/dev/null; then
        fail "did not expect '$needle' in $path"
    fi
}

assert_eq() {
    local expected="$1"
    local actual="$2"
    local message="$3"
    [[ "$expected" == "$actual" ]] || fail "$message (expected '$expected', got '$actual')"
}

assert_same_file() {
    local expected="$1"
    local actual="$2"
    cmp -s "$expected" "$actual" || fail "expected matching file contents: $expected vs $actual"
}

file_mtime() {
    local path="$1"
    stat -f '%m' "$path" 2>/dev/null || stat -c '%Y' "$path"
}

make_test_root() {
    mktemp -d "${repo_root}/.tmp-installer.XXXXXX"
}

setup_fixture_repo() {
    local test_root="$1"
    local source_root="${test_root}/source"

    mkdir -p \
        "${source_root}/hooks/claude" \
        "${source_root}/hooks/copilot" \
        "${source_root}/examples" \
        "${source_root}/crates/zellij-ai-panel" \
        "${source_root}/target/wasm32-wasip1/release"

    cp "${repo_root}/install.sh" "${source_root}/install.sh"
    cp "${repo_root}/hooks/claude/forward_to_zellij.sh" "${source_root}/hooks/claude/forward_to_zellij.sh"
    cp "${repo_root}/hooks/copilot/forward_to_zellij.sh" "${source_root}/hooks/copilot/forward_to_zellij.sh"
    cp "${repo_root}/examples/zellij-ai-panel.keybinds.kdl" "${source_root}/examples/zellij-ai-panel.keybinds.kdl"
    cp "${repo_root}/crates/zellij-ai-panel/Cargo.toml" "${source_root}/crates/zellij-ai-panel/Cargo.toml"
    cp -R "${repo_root}/skills" "${source_root}/skills"
    chmod +x "${source_root}/install.sh"

    printf 'fake wasm v1\n' > "${source_root}/target/wasm32-wasip1/release/zellij_ai_panel.wasm"

    echo "${source_root}"
}

run_installer() {
    local home_dir="$1"
    shift
    HOME="$home_dir" "$@"
}

run_installer_with_shell() {
    local shell_bin="$1"
    local home_dir="$2"
    shift 2
    HOME="$home_dir" "$shell_bin" "$@"
}

test_help_output() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root
    source_root="$(setup_fixture_repo "$test_root")"

    local help_output
    help_output="$(run_installer "${test_root}/home" "${source_root}/install.sh" --help)"
    [[ "$help_output" == *"Usage:"* ]] || fail "expected top-level help usage"
    [[ "$help_output" == *"install|update|uninstall"* ]] || fail "expected subcommands in top-level help"

    local install_help_output
    install_help_output="$(run_installer "${test_root}/home" "${source_root}/install.sh" install --help)"
    [[ "$install_help_output" == *"--skip-build"* ]] || fail "expected install help to mention --skip-build"
    [[ "$install_help_output" == *"--skip-skills"* ]] || fail "expected install help to mention --skip-skills"
    [[ "$install_help_output" == *"Usage:"* ]] || fail "expected install help usage"

    local update_help_output
    update_help_output="$(run_installer "${test_root}/home" "${source_root}/install.sh" update --help)"
    [[ "$update_help_output" == *"--skip-build"* ]] || fail "expected update help to mention --skip-build"
    [[ "$update_help_output" == *"--skip-skills"* ]] || fail "expected update help to mention --skip-skills"
    [[ "$update_help_output" == *"Usage:"* ]] || fail "expected update help usage"

    local uninstall_help_output
    uninstall_help_output="$(run_installer "${test_root}/home" "${source_root}/install.sh" uninstall --help)"
    [[ "$uninstall_help_output" == *"--keep-config"* ]] || fail "expected uninstall help to mention --keep-config"
    [[ "$uninstall_help_output" == *"Usage:"* ]] || fail "expected uninstall help usage"

    pass "help output"
}

test_portable_system_bash() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"

    run_installer_with_shell "/bin/bash" "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    assert_file_exists "${home_dir}/.local/share/zellij-ai/zellij_ai_panel.wasm"
    assert_file_exists "${home_dir}/.local/share/zellij-ai/manifest.json"

    pass "portable system bash"
}

test_unknown_command() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root
    source_root="$(setup_fixture_repo "$test_root")"

    set +e
    local output
    output="$(run_installer "${test_root}/home" "${source_root}/install.sh" nope 2>&1)"
    local status=$?
    set -e

    [[ $status -ne 0 ]] || fail "unknown command should fail"
    [[ "$output" == *"Unknown command"* ]] || fail "expected unknown command message"
    [[ "$output" == *"Usage:"* ]] || fail "expected usage for unknown command"

    pass "unknown command"
}

test_install_existing_config() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.config/zellij"
    cat <<'KDL' > "${home_dir}/.config/zellij/config.kdl"
keybinds clear-defaults=true {
    normal {
        bind "Ctrl b" { SwitchToMode "Locked" }
    }
}
KDL

    local output
    output="$(run_installer "$home_dir" "${source_root}/install.sh" install --skip-build)"

    local install_dir="${home_dir}/.local/share/zellij-ai"
    local state_dir="${home_dir}/.config/zellij-ai"
    local config_file="${home_dir}/.config/zellij/config.kdl"
    local wasm_path="${install_dir}/zellij_ai_panel.wasm"
    local manifest_path="${install_dir}/manifest.json"
    local claude_hook="${install_dir}/hooks/claude/forward_to_zellij.sh"
    local copilot_hook="${install_dir}/hooks/copilot/forward_to_zellij.sh"

    assert_file_exists "$wasm_path"
    assert_file_exists "$manifest_path"
    assert_file_exists "$claude_hook"
    assert_file_exists "$copilot_hook"
    [[ -d "$state_dir" ]] || fail "expected state directory"

    jq -e --arg source "$source_root" '.version == "0.1.0" and .source_dir == $source and (.install_date | length > 0)' "$manifest_path" >/dev/null || fail "manifest did not contain expected fields"

    assert_contains "$claude_hook" 'plugin_url="${ZELLIJ_AI_PLUGIN_URL:-file:${HOME}/.local/share/zellij-ai/zellij_ai_panel.wasm}"'
    assert_contains "$copilot_hook" 'plugin_url="${ZELLIJ_AI_PLUGIN_URL:-file:${HOME}/.local/share/zellij-ai/zellij_ai_panel.wasm}"'
    assert_contains "$config_file" '// BEGIN zellij-ai-panel'
    assert_contains "$config_file" 'LaunchOrFocusPlugin "file:'"${home_dir}"'/.local/share/zellij-ai/zellij_ai_panel.wasm"'
    assert_contains "$config_file" '// END zellij-ai-panel'
    assert_contains "$config_file" 'bind "Ctrl b" { SwitchToMode "Locked" }'

    [[ "$output" == *'"PostToolUse"'* ]] || fail "expected Claude settings snippet in output"
    [[ "$output" == *"${install_dir}/hooks/claude/forward_to_zellij.sh"* ]] || fail "expected installed Claude hook path in output"

    local json_block
    json_block="$(OUTPUT="$output" python - <<'PY'
import os
text = os.environ['OUTPUT']
start = text.find('{')
if start == -1:
    raise SystemExit(1)
depth = 0
end = None
for index, char in enumerate(text[start:], start=start):
    if char == '{':
        depth += 1
    elif char == '}':
        depth -= 1
        if depth == 0:
            end = index + 1
            break
if end is None:
    raise SystemExit(1)
print(text[start:end])
PY
)"
    printf '%s\n' "$json_block" | jq -e --arg command "${install_dir}/hooks/claude/forward_to_zellij.sh" '.hooks.PostToolUse[0].matcher == "Bash" and .hooks.PostToolUse[0].hooks[0].type == "command" and .hooks.PostToolUse[0].hooks[0].command == $command' >/dev/null || fail "expected valid Claude settings JSON"

    pass "install existing config"
}

test_install_without_config() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    local config_file="${home_dir}/.config/zellij/config.kdl"
    assert_file_exists "$config_file"
    assert_contains "$config_file" '// BEGIN zellij-ai-panel'
    assert_contains "$config_file" 'bind "Ctrl g" {'
    assert_contains "$config_file" '// END zellij-ai-panel'

    pass "install without config"
}

test_install_skills_claude() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.claude"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    local installed_skill_dir="${home_dir}/.claude/skills/zellij-cli"
    assert_file_exists "${installed_skill_dir}/SKILL.md"
    assert_file_exists "${installed_skill_dir}/agents/openai.yaml"
    assert_same_file "${source_root}/skills/zellij-cli/SKILL.md" "${installed_skill_dir}/SKILL.md"
    assert_same_file "${source_root}/skills/zellij-cli/agents/openai.yaml" "${installed_skill_dir}/agents/openai.yaml"

    pass "install skills claude"
}

test_install_skills_codex() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir codex_home
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    codex_home="${test_root}/codex-home"
    mkdir -p "$codex_home"

    run_installer "$home_dir" env CODEX_HOME="$codex_home" "${source_root}/install.sh" install --skip-build >/dev/null

    local installed_skill_dir="${codex_home}/skills/zellij-cli"
    assert_file_exists "${installed_skill_dir}/SKILL.md"
    assert_file_exists "${installed_skill_dir}/agents/openai.yaml"
    assert_same_file "${source_root}/skills/zellij-cli/SKILL.md" "${installed_skill_dir}/SKILL.md"
    assert_same_file "${source_root}/skills/zellij-cli/agents/openai.yaml" "${installed_skill_dir}/agents/openai.yaml"

    pass "install skills codex"
}

test_install_warns_missing_claude() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir stdout_file stderr_file
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    stdout_file="${test_root}/stdout.txt"
    stderr_file="${test_root}/stderr.txt"
    mkdir -p "${home_dir}/.codex"

    set +e
    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >"$stdout_file" 2>"$stderr_file"
    local status=$?
    set -e

    assert_eq "0" "$status" "install should continue when Claude directory is missing"
    assert_contains "$stderr_file" 'WARNING: Skipping Claude skills install because ~/.claude/ does not exist'

    pass "install warns missing claude"
}

test_install_warns_missing_codex() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir stdout_file stderr_file
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    stdout_file="${test_root}/stdout.txt"
    stderr_file="${test_root}/stderr.txt"
    mkdir -p "${home_dir}/.claude"

    set +e
    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >"$stdout_file" 2>"$stderr_file"
    local status=$?
    set -e

    assert_eq "0" "$status" "install should continue when Codex directory is missing"
    assert_contains "$stderr_file" 'WARNING: Skipping Codex skills install because CODEX_HOME and ~/.codex/ do not exist'

    pass "install warns missing codex"
}

test_install_idempotent() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.config/zellij"
    cat <<'KDL' > "${home_dir}/.config/zellij/config.kdl"
keybinds clear-defaults=true {
    normal {
        bind "Ctrl b" { SwitchToMode "Locked" }
    }
}
KDL

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    local config_file="${home_dir}/.config/zellij/config.kdl"
    local backup_file="${home_dir}/.config/zellij-ai/config.kdl.bak"
    local claude_hook="${home_dir}/.local/share/zellij-ai/hooks/claude/forward_to_zellij.sh"
    local before_hash after_hash
    before_hash="$(shasum -a 256 "$claude_hook" | awk '{print $1}')"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    after_hash="$(shasum -a 256 "$claude_hook" | awk '{print $1}')"
    assert_eq "$before_hash" "$after_hash" "hook should remain unchanged across re-install"

    local begin_count end_count
    begin_count="$(grep -c '^// BEGIN zellij-ai-panel$' "$config_file")"
    end_count="$(grep -c '^// END zellij-ai-panel$' "$config_file")"
    assert_eq "1" "$begin_count" "expected single begin sentinel"
    assert_eq "1" "$end_count" "expected single end sentinel"

    assert_file_exists "$backup_file"
    assert_contains "$backup_file" 'bind "Ctrl b" { SwitchToMode "Locked" }'
    assert_not_contains "$backup_file" '// BEGIN zellij-ai-panel'

    pass "install idempotent"
}

test_update_refreshes_artifacts() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    local installed_wasm="${home_dir}/.local/share/zellij-ai/zellij_ai_panel.wasm"
    local copilot_hook="${home_dir}/.local/share/zellij-ai/hooks/copilot/forward_to_zellij.sh"
    local before_mtime before_hook_mtime
    before_mtime="$(file_mtime "$installed_wasm")"
    before_hook_mtime="$(file_mtime "$copilot_hook")"

    sleep 1
    printf 'fake wasm v2\n' > "${source_root}/target/wasm32-wasip1/release/zellij_ai_panel.wasm"
    run_installer "$home_dir" "${source_root}/install.sh" update --skip-build >/dev/null

    local after_mtime after_hook_mtime content begin_count end_count
    after_mtime="$(file_mtime "$installed_wasm")"
    after_hook_mtime="$(file_mtime "$copilot_hook")"
    content="$(cat "$installed_wasm")"
    begin_count="$(grep -c '^// BEGIN zellij-ai-panel$' "${home_dir}/.config/zellij/config.kdl")"
    end_count="$(grep -c '^// END zellij-ai-panel$' "${home_dir}/.config/zellij/config.kdl")"

    [[ "$content" == "fake wasm v2" ]] || fail "expected updated wasm content"
    [[ "$after_mtime" -gt "$before_mtime" ]] || fail "expected wasm mtime to increase"
    [[ "$after_hook_mtime" -gt "$before_hook_mtime" ]] || fail "expected hook mtime to increase"
    assert_eq "1" "$begin_count" "expected single begin sentinel after update"
    assert_eq "1" "$end_count" "expected single end sentinel after update"
    assert_contains "$copilot_hook" 'plugin_url="${ZELLIJ_AI_PLUGIN_URL:-file:${HOME}/.local/share/zellij-ai/zellij_ai_panel.wasm}"'

    pass "update refreshes artifacts"
}

test_update_refreshes_skills() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.claude" "${home_dir}/.codex"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    printf '# updated skill\n' > "${source_root}/skills/zellij-cli/SKILL.md"
    printf 'stale claude\n' > "${home_dir}/.claude/skills/zellij-cli/SKILL.md"
    printf 'stale codex\n' > "${home_dir}/.codex/skills/zellij-cli/SKILL.md"

    run_installer "$home_dir" "${source_root}/install.sh" update --skip-build >/dev/null

    assert_same_file "${source_root}/skills/zellij-cli/SKILL.md" "${home_dir}/.claude/skills/zellij-cli/SKILL.md"
    assert_same_file "${source_root}/skills/zellij-cli/SKILL.md" "${home_dir}/.codex/skills/zellij-cli/SKILL.md"

    pass "update refreshes skills"
}

test_install_skills_atomic_copy() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.claude" "${home_dir}/.codex"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    assert_file_exists "${home_dir}/.claude/skills/zellij-cli/SKILL.md"
    assert_file_exists "${home_dir}/.claude/skills/zellij-cli/agents/openai.yaml"
    assert_file_exists "${home_dir}/.claude/skills/zellij-cli/references/workspace-orchestration.md"
    assert_file_exists "${home_dir}/.codex/skills/zellij-cli/SKILL.md"
    assert_file_exists "${home_dir}/.codex/skills/zellij-cli/agents/openai.yaml"
    assert_file_exists "${home_dir}/.codex/skills/zellij-cli/references/workspace-orchestration.md"
    compgen -G "${home_dir}/.claude/skills/.zellij-cli.tmp.*" >/dev/null && fail "expected Claude temp skill directory to be cleaned up"
    compgen -G "${home_dir}/.codex/skills/.zellij-cli.tmp.*" >/dev/null && fail "expected Codex temp skill directory to be cleaned up"

    pass "install skills atomic copy"
}

test_install_skip_skills() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.claude" "${home_dir}/.codex"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build --skip-skills >/dev/null

    assert_dir_missing "${home_dir}/.claude/skills/zellij-cli"
    assert_dir_missing "${home_dir}/.codex/skills/zellij-cli"

    pass "install skip skills"
}

test_manifest_includes_skills() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir manifest_path claude_target codex_target
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.claude" "${home_dir}/.codex"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null

    manifest_path="${home_dir}/.local/share/zellij-ai/manifest.json"
    claude_target="${home_dir}/.claude/skills/zellij-cli"
    codex_target="${home_dir}/.codex/skills/zellij-cli"

    jq -e \
        --arg claude_target "$claude_target" \
        --arg codex_target "$codex_target" \
        '(.skills | length) == 2 and ([.skills[] | select(.name == "zellij-cli" and .target_dir == $claude_target)] | length) == 1 and ([.skills[] | select(.name == "zellij-cli" and .target_dir == $codex_target)] | length) == 1' \
        "$manifest_path" >/dev/null || fail "expected manifest to include installed skills"

    pass "manifest includes skills"
}

test_uninstall_removes_artifacts() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.config/zellij"
    printf 'layout { pane }\n' > "${home_dir}/.config/zellij/config.kdl"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null
    mkdir -p "${home_dir}/.config/zellij-ai"
    printf '{"tabs":[]}' > "${home_dir}/.config/zellij-ai/snapshot.json"

    run_installer "$home_dir" "${source_root}/install.sh" uninstall >/dev/null

    assert_dir_missing "${home_dir}/.local/share/zellij-ai"
    assert_dir_missing "${home_dir}/.config/zellij-ai"
    assert_not_contains "${home_dir}/.config/zellij/config.kdl" '// BEGIN zellij-ai-panel'
    assert_contains "${home_dir}/.config/zellij/config.kdl" 'layout { pane }'

    pass "uninstall removes artifacts"
}

test_uninstall_removes_skills() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"
    mkdir -p "${home_dir}/.claude" "${home_dir}/.codex"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null
    run_installer "$home_dir" "${source_root}/install.sh" uninstall >/dev/null

    assert_dir_missing "${home_dir}/.claude/skills/zellij-cli"
    assert_dir_missing "${home_dir}/.codex/skills/zellij-cli"

    pass "uninstall removes skills"
}

test_uninstall_keep_config() {
    local test_root
    test_root="$(make_test_root)"
    trap "rm -rf \"$test_root\"" RETURN

    local source_root home_dir
    source_root="$(setup_fixture_repo "$test_root")"
    home_dir="${test_root}/home"

    run_installer "$home_dir" "${source_root}/install.sh" install --skip-build >/dev/null
    run_installer "$home_dir" "${source_root}/install.sh" uninstall --keep-config >/dev/null

    assert_dir_missing "${home_dir}/.local/share/zellij-ai"
    assert_dir_missing "${home_dir}/.config/zellij-ai"
    assert_contains "${home_dir}/.config/zellij/config.kdl" '// BEGIN zellij-ai-panel'

    pass "uninstall keep-config"
}

test_readme_documents_skills_installation() {
    local readme_path="${repo_root}/README.md"

    assert_contains "$readme_path" '## Skills installation'
    assert_contains "$readme_path" '~/.claude/skills/<skill-name>/'
    assert_contains "$readme_path" '${CODEX_HOME:-~/.codex}/skills/<skill-name>/'
    assert_contains "$readme_path" '--skip-skills'

    pass "readme documents skills installation"
}

run_tests() {
    local tests=(
        test_help_output
        test_portable_system_bash
        test_unknown_command
        test_install_existing_config
        test_install_without_config
        test_install_skills_claude
        test_install_skills_codex
        test_install_warns_missing_claude
        test_install_warns_missing_codex
        test_install_idempotent
        test_update_refreshes_artifacts
        test_update_refreshes_skills
        test_install_skills_atomic_copy
        test_install_skip_skills
        test_manifest_includes_skills
        test_uninstall_removes_artifacts
        test_uninstall_removes_skills
        test_uninstall_keep_config
        test_readme_documents_skills_installation
    )

    if [[ $# -gt 0 ]]; then
        tests=("$@")
    fi

    local test_name
    for test_name in "${tests[@]}"; do
        echo "==> ${test_name}"
        "$test_name"
    done

    echo "All ${#tests[@]} installer tests passed"
}

run_tests "$@"
