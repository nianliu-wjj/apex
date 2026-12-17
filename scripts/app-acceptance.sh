#!/usr/bin/env bash
# U4 三个独立真实应用无头验收脚本（macOS / Linux）
set -euo pipefail

OS_TAG="${APEX_ACCEPTANCE_OS:-$(uname -s | tr '[:upper:]' '[:lower:]')}"
DATE_TAG="${APEX_ACCEPTANCE_DATE:-2026-12-17}"

for app in markdown-studio ops-console data-workbench; do
  out_dir="evidence/apps/${app}"
  mkdir -p "$out_dir"
  out_file="${out_dir}/headless-${OS_TAG}-${DATE_TAG}.json"
  cargo run -p "apex-app-${app}" --bin "$app" -- --headless | tee "$out_file"
  echo "app=${app} smoke=ok evidence=${out_file}"
done
