#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd -- "${script_dir}/../.." && pwd)"
plugin_url="${ZELLIJ_AI_PLUGIN_URL:-file:${repo_root}/target/wasm32-wasip1/debug/zellij_ai_panel.wasm}"
payload_source="${1:-/dev/stdin}"
if [[ -z "${ZELLIJ_PANE_ID:-}" ]]; then
  echo "warning: ZELLIJ_PANE_ID is not set; refusing to forward hook payload" >&2
  exit 1
fi

if ! [[ "${ZELLIJ_PANE_ID}" =~ ^[0-9]+$ ]]; then
  echo "warning: ZELLIJ_PANE_ID must be numeric; refusing to forward hook payload" >&2
  exit 1
fi

pane_id="${ZELLIJ_PANE_ID}"
payload="$(jq -c \
  --arg source "copilot" \
  --arg workspace "${ZELLIJ_SESSION_NAME:-unknown}" \
  --arg cwd "${PWD}" \
  --argjson pane_id "${pane_id}" \
  '. + {
      source: $source,
      workspace: (.workspace // $workspace),
      cwd: (.cwd // $cwd),
      pane_id: $pane_id
    }' \
  "${payload_source}")"

if [[ "${ZELLIJ_AI_ECHO_ONLY:-0}" == "1" ]]; then
  printf '%s\n' "${payload}"
else
  zellij pipe --plugin "${plugin_url}" --name zellij-ai-hook -- "${payload}"
fi
