#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
DEFAULT_SOURCE_DIR="${SCRIPT_DIR}"
INSTALL_DIR="${HOME}/.local/share/zellij-ai"
STATE_DIR="${HOME}/.config/zellij-ai"
CONFIG_DIR="${HOME}/.config/zellij"
CONFIG_FILE="${CONFIG_DIR}/config.kdl"
MANIFEST_FILE="${INSTALL_DIR}/manifest.json"
WASM_NAME="zellij_ai_panel.wasm"
WASM_INSTALL_PATH="${INSTALL_DIR}/${WASM_NAME}"
HOOKS_DIR="${INSTALL_DIR}/hooks"
SENTINEL_BEGIN='// BEGIN zellij-ai-panel'
SENTINEL_END='// END zellij-ai-panel'

usage() {
    cat <<'EOF'
Usage: install.sh <install|update|uninstall> [options]

Commands:
  install       Build and install the plugin, hooks, and keybinds.
  update        Rebuild and refresh the installed plugin, hooks, and keybinds.
  uninstall     Remove installed files and optionally keep the keybind block.

Global help:
  install.sh --help
  install.sh <command> --help
EOF
}

usage_install() {
    cat <<'EOF'
Usage: install.sh install [--skip-build] [--skip-skills] [--source-dir PATH]

Options:
  --skip-build       Skip cargo build and use the existing release WASM artifact.
  --skip-skills      Skip installing repo skills into supported AI CLI homes.
  --source-dir PATH  Override the source directory used to find the repo files.
  --help             Show this help.
EOF
}

usage_update() {
    cat <<'EOF'
Usage: install.sh update [--skip-build] [--skip-skills] [--source-dir PATH]

Options:
  --skip-build       Skip cargo build and use the existing release WASM artifact.
  --skip-skills      Skip installing repo skills into supported AI CLI homes.
  --source-dir PATH  Override the source directory used to find the repo files.
  --help             Show this help.
EOF
}

usage_uninstall() {
    cat <<'EOF'
Usage: install.sh uninstall [--keep-config]

Options:
  --keep-config  Preserve the injected keybind block in config.kdl.
  --help         Show this help.
EOF
}

die() {
    echo "$*" >&2
    exit 1
}

check_dependencies() {
    local missing=()
    command -v jq >/dev/null 2>&1 || missing+=("jq")
    if [[ ${#missing[@]} -gt 0 ]]; then
        die "Missing required dependencies: ${missing[*]}. Install them before running this script."
    fi
}

account_home_dir() {
    local user_name
    user_name="$(id -un)"

    if command -v getent >/dev/null 2>&1; then
        getent passwd "$user_name" | cut -d: -f6
        return
    fi

    if command -v dscl >/dev/null 2>&1; then
        dscl . -read "/Users/${user_name}" NFSHomeDirectory | awk '{print $2}'
        return
    fi

    eval "printf '%s\\n' ~${user_name}"
}

canonical_dir() {
    local path="$1"
    [[ -d "$path" ]] || die "Directory does not exist: $path"
    (cd -- "$path" && pwd)
}

installer_version() {
    local cargo_toml="$1/crates/zellij-ai-panel/Cargo.toml"
    [[ -f "$cargo_toml" ]] || die "Missing Cargo.toml: $cargo_toml"
    awk -F ' = ' '/^version = / { gsub(/"/, "", $2); print $2; exit }' "$cargo_toml"
}

release_wasm_path() {
    local source_dir="$1"
    echo "${source_dir}/target/wasm32-wasip1/release/${WASM_NAME}"
}

build_wasm() {
    local source_dir="$1"
    local wasm_path account_home
    wasm_path="$(release_wasm_path "$source_dir")"
    account_home="$(account_home_dir)"

    echo "Building ${WASM_NAME} from ${source_dir}"
    (
        cd -- "$source_dir"
        if [[ -z "${CARGO_HOME:-}" && -d "${account_home}/.cargo" ]]; then
            export CARGO_HOME="${account_home}/.cargo"
        fi
        if [[ -z "${RUSTUP_HOME:-}" && -d "${account_home}/.rustup" ]]; then
            export RUSTUP_HOME="${account_home}/.rustup"
        fi
        cargo build -p zellij-ai-panel --target wasm32-wasip1 --release
    )
    [[ -f "$wasm_path" ]] || die "Missing built artifact: $wasm_path"
}

ensure_release_wasm() {
    local source_dir="$1"
    local wasm_path
    wasm_path="$(release_wasm_path "$source_dir")"
    [[ -f "$wasm_path" ]] || die "Missing release artifact: $wasm_path"
}

ensure_dirs() {
    mkdir -p "$INSTALL_DIR" "$STATE_DIR" "$HOOKS_DIR/claude" "$HOOKS_DIR/copilot" "$CONFIG_DIR"
}

keybind_block() {
    cat <<EOF
${SENTINEL_BEGIN}
keybinds {
    normal {
        bind "Ctrl g" {
            LaunchOrFocusPlugin "file:${WASM_INSTALL_PATH}" {
                floating true
                move_to_focused_tab true
            }
        }
    }
}
${SENTINEL_END}
EOF
}

remove_existing_block() {
    local file="$1"
    local temp_file="${file}.zellij-ai-panel.tmp"

    [[ -f "$file" ]] || return 0

    # Warn if sentinel markers are corrupted (BEGIN without END)
    if grep -qF "$SENTINEL_BEGIN" "$file" && ! grep -qF "$SENTINEL_END" "$file"; then
        echo "WARNING: Found BEGIN sentinel without matching END in ${file}." >&2
        echo "  The config may have been manually edited. A backup is at ${STATE_DIR}/config.kdl.bak" >&2
    fi

    awk -v begin="$SENTINEL_BEGIN" -v end="$SENTINEL_END" '
        $0 == begin { skip = 1; next }
        $0 == end { skip = 0; next }
        skip == 0 { print }
    ' "$file" > "$temp_file"
    mv "$temp_file" "$file"
}

inject_keybind_block() {
    local backup_file="${STATE_DIR}/config.kdl.bak"

    mkdir -p "$CONFIG_DIR"
    if [[ -f "$CONFIG_FILE" ]]; then
        if [[ ! -f "$backup_file" ]]; then
            cp "$CONFIG_FILE" "$backup_file"
        fi
    else
        : > "$CONFIG_FILE"
    fi

    remove_existing_block "$CONFIG_FILE"

    if [[ -s "$CONFIG_FILE" ]]; then
        printf '\n' >> "$CONFIG_FILE"
    fi
    keybind_block >> "$CONFIG_FILE"
    printf '\n' >> "$CONFIG_FILE"
}

patch_hook() {
    local source_hook="$1"
    local dest_hook="$2"
    local temp_hook="${dest_hook}.tmp"
    local old_default='plugin_url="${ZELLIJ_AI_PLUGIN_URL:-file:${repo_root}/target/wasm32-wasip1/debug/zellij_ai_panel.wasm}"'
    local new_default='plugin_url="${ZELLIJ_AI_PLUGIN_URL:-file:${HOME}/.local/share/zellij-ai/zellij_ai_panel.wasm}"'

    [[ -f "$source_hook" ]] || die "Missing hook script: $source_hook"

    awk -v old="$old_default" -v new="$new_default" '
        { if ($0 == old) { print new } else { print } }
    ' "$source_hook" > "$temp_hook"
    chmod +x "$temp_hook"
    mv "$temp_hook" "$dest_hook"
}

install_hooks() {
    local source_dir="$1"
    patch_hook "$source_dir/hooks/claude/forward_to_zellij.sh" "$HOOKS_DIR/claude/forward_to_zellij.sh"
    patch_hook "$source_dir/hooks/copilot/forward_to_zellij.sh" "$HOOKS_DIR/copilot/forward_to_zellij.sh"
}

install_skill_tree() {
    local source_skill_dir="$1"
    local target_skills_dir="$2"
    local skill_name dest_dir temp_dir

    skill_name="$(basename "$source_skill_dir")"
    dest_dir="${target_skills_dir}/${skill_name}"
    temp_dir="${target_skills_dir}/.${skill_name}.tmp.$$"

    rm -rf "$temp_dir"
    cp -R "$source_skill_dir" "$temp_dir"
    rm -rf "$dest_dir"
    mv "$temp_dir" "$dest_dir"
}

install_skills_into_target() {
    local skills_source_dir="$1"
    local target_root="$2"
    local skill_dir

    mkdir -p "${target_root}/skills"
    for skill_dir in "${skills_source_dir}"/*; do
        [[ -d "$skill_dir" ]] || continue
        install_skill_tree "$skill_dir" "${target_root}/skills"
    done
}

install_skills() {
    local source_dir="$1"
    local skills_source_dir="${source_dir}/skills"
    local claude_dir="${HOME}/.claude"
    local codex_dir="${CODEX_HOME:-${HOME}/.codex}"

    [[ -d "$skills_source_dir" ]] || return 0

    if [[ -d "$claude_dir" ]]; then
        install_skills_into_target "$skills_source_dir" "$claude_dir"
    else
        echo "WARNING: Skipping Claude skills install because ~/.claude/ does not exist" >&2
    fi

    if [[ -d "$codex_dir" ]]; then
        install_skills_into_target "$skills_source_dir" "$codex_dir"
    else
        echo "WARNING: Skipping Codex skills install because CODEX_HOME and ~/.codex/ do not exist" >&2
    fi
}

uninstall_skills() {
    local source_dir="$1"
    local skills_source_dir="${source_dir}/skills"
    local claude_dir="${HOME}/.claude"
    local codex_dir="${CODEX_HOME:-${HOME}/.codex}"
    local skill_dir skill_name

    [[ -d "$skills_source_dir" ]] || return 0

    for skill_dir in "${skills_source_dir}"/*; do
        [[ -d "$skill_dir" ]] || continue
        skill_name="$(basename "$skill_dir")"
        rm -rf "${claude_dir}/skills/${skill_name}" "${codex_dir}/skills/${skill_name}"
    done
}

copy_wasm() {
    local source_dir="$1"
    cp "$(release_wasm_path "$source_dir")" "$WASM_INSTALL_PATH"
}

manifest_skills_json() {
    local source_dir="$1"
    local skip_skills="$2"
    local skills_source_dir="${source_dir}/skills"
    local claude_dir="${HOME}/.claude"
    local codex_dir="${CODEX_HOME:-${HOME}/.codex}"
    local skills_json='[]'
    local skill_dir skill_name

    if [[ "$skip_skills" == "1" || ! -d "$skills_source_dir" ]]; then
        printf '%s\n' "$skills_json"
        return 0
    fi

    if [[ -d "$claude_dir" ]]; then
        for skill_dir in "${skills_source_dir}"/*; do
            [[ -d "$skill_dir" ]] || continue
            skill_name="$(basename "$skill_dir")"
            skills_json="$(printf '%s\n' "$skills_json" | jq --arg name "$skill_name" --arg platform "claude" --arg target_dir "${claude_dir}/skills/${skill_name}" '. + [{name: $name, platform: $platform, target_dir: $target_dir}]')"
        done
    fi

    if [[ -d "$codex_dir" ]]; then
        for skill_dir in "${skills_source_dir}"/*; do
            [[ -d "$skill_dir" ]] || continue
            skill_name="$(basename "$skill_dir")"
            skills_json="$(printf '%s\n' "$skills_json" | jq --arg name "$skill_name" --arg platform "codex" --arg target_dir "${codex_dir}/skills/${skill_name}" '. + [{name: $name, platform: $platform, target_dir: $target_dir}]')"
        done
    fi

    printf '%s\n' "$skills_json"
}

write_manifest() {
    local source_dir="$1"
    local action="$2"
    local skip_skills="$3"
    local version skills_json
    version="$(installer_version "$source_dir")"
    skills_json="$(manifest_skills_json "$source_dir" "$skip_skills")"

    jq -n \
        --arg version "$version" \
        --arg source_dir "$source_dir" \
        --arg install_date "$(date -u +"%Y-%m-%dT%H:%M:%SZ")" \
        --arg wasm_path "$WASM_INSTALL_PATH" \
        --arg action "$action" \
        --argjson skills "$skills_json" \
        '{
            version: $version,
            source_dir: $source_dir,
            install_date: $install_date,
            wasm_path: $wasm_path,
            action: $action,
            skills: $skills
        }' > "$MANIFEST_FILE"
}

print_claude_instructions() {
    local hook_path="$HOOKS_DIR/claude/forward_to_zellij.sh"
    local json
    json="$(jq -n --arg command "$hook_path" '{hooks:{PostToolUse:[{matcher:"Bash",hooks:[{type:"command",command:$command}]}]}}')"

    cat <<EOF
Claude Code hook setup:
Add this JSON to ~/.claude/settings.json:
${json}
EOF
}

action_label() {
    printf '%s' "$1" | awk '{print toupper(substr($0, 1, 1)) substr($0, 2)}'
}

manifest_source_dir() {
    [[ -f "$MANIFEST_FILE" ]] || return 1
    jq -r '.source_dir // empty' "$MANIFEST_FILE"
}

uninstall_manifest_skills() {
    local target_dir

    [[ -f "$MANIFEST_FILE" ]] || return 0
    while IFS= read -r target_dir; do
        [[ -n "$target_dir" ]] || continue
        rm -rf "$target_dir"
    done < <(jq -r '.skills[]?.target_dir // empty' "$MANIFEST_FILE")
}

perform_install_like() {
    local action="$1"
    local source_dir="$2"
    local skip_build="$3"
    local skip_skills="$4"

    ensure_dirs

    if [[ "$skip_build" == "1" ]]; then
        ensure_release_wasm "$source_dir"
    else
        build_wasm "$source_dir"
    fi

    copy_wasm "$source_dir"
    install_hooks "$source_dir"
    if [[ "$skip_skills" != "1" ]]; then
        install_skills "$source_dir"
    fi
    inject_keybind_block
    write_manifest "$source_dir" "$action" "$skip_skills"
    print_claude_instructions
    echo "$(action_label "$action") complete: ${INSTALL_DIR}"
}

perform_uninstall() {
    local keep_config="$1"
    local source_dir

    if [[ "$keep_config" != "1" ]] && [[ -f "$CONFIG_FILE" ]]; then
        remove_existing_block "$CONFIG_FILE"
    fi

    uninstall_manifest_skills

    source_dir="$(manifest_source_dir || true)"
    if [[ -n "$source_dir" ]]; then
        uninstall_skills "$source_dir"
    fi

    rm -rf "$INSTALL_DIR" "$STATE_DIR"
    echo "Uninstall complete: removed ${INSTALL_DIR} and ${STATE_DIR}"
}

main() {
    local command="${1:-}"
    local skip_build=0
    local skip_skills=0
    local keep_config=0
    local source_dir="${DEFAULT_SOURCE_DIR}"

    case "$command" in
        ""|-h|--help|help)
            usage
            exit 0
            ;;
        install|update|uninstall)
            shift
            ;;
        *)
            echo "Unknown command: $command" >&2
            usage >&2
            exit 1
            ;;
    esac

    while [[ $# -gt 0 ]]; do
        case "$1" in
            -h|--help)
                case "$command" in
                    install) usage_install ;;
                    update) usage_update ;;
                    uninstall) usage_uninstall ;;
                esac
                exit 0
                ;;
            --skip-build)
                [[ "$command" == "install" || "$command" == "update" ]] || die "--skip-build is only supported for install and update"
                skip_build=1
                ;;
            --keep-config)
                [[ "$command" == "uninstall" ]] || die "--keep-config is only supported for uninstall"
                keep_config=1
                ;;
            --skip-skills)
                [[ "$command" == "install" || "$command" == "update" ]] || die "--skip-skills is only supported for install and update"
                skip_skills=1
                ;;
            --source-dir)
                [[ "$command" == "install" || "$command" == "update" ]] || die "--source-dir is only supported for install and update"
                [[ $# -ge 2 ]] || die "--source-dir requires a path"
                source_dir="$2"
                shift
                ;;
            *)
                die "Unknown option for ${command}: $1"
                ;;
        esac
        shift
    done

    source_dir="$(canonical_dir "$source_dir")"
    check_dependencies

    case "$command" in
        install)
            perform_install_like install "$source_dir" "$skip_build" "$skip_skills"
            ;;
        update)
            perform_install_like update "$source_dir" "$skip_build" "$skip_skills"
            ;;
        uninstall)
            perform_uninstall "$keep_config"
            ;;
    esac
}

main "$@"
