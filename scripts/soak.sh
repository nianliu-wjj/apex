#!/usr/bin/env bash
# 60 分钟长稳门禁（U3 / §10 性能）：启动真实窗口运行指定时长，定期采样 RSS，校验内存增长不超过阈值。
set -euo pipefail

RUN_SECONDS="${APEX_SOAK_SECONDS:-3600}"
SAMPLE_INTERVAL="${APEX_SOAK_SAMPLE_INTERVAL:-30}"
WARMUP_SECONDS="${APEX_SOAK_WARMUP_SECONDS:-2}"
MAX_GROWTH_PCT="${APEX_SOAK_MAX_GROWTH_PCT:-20}"
BIN="${1:-target/release/examples/hello}"
LOG="${APEX_SOAK_LOG:-target/soak.log}"

mkdir -p "$(dirname "$LOG")"

"$BIN" --software --soak-seconds="$RUN_SECONDS" >"$LOG" 2>&1 &
pid=$!
first_rss=""
last_rss=0
peak_rss=0
samples=0

# 等待窗口创建与首帧完成后再记录稳态 RSS 基线，避免将进程初始化瞬间误判为稳态。
if [ "$WARMUP_SECONDS" -gt 0 ] && kill -0 "$pid" 2>/dev/null; then
  sleep "$WARMUP_SECONDS"
fi

while kill -0 "$pid" 2>/dev/null; do
  rss="$(ps -o rss= -p "$pid" 2>/dev/null | tr -d ' ' || true)"
  if [ -n "${rss:-}" ] && [ "$rss" -gt 0 ]; then
    samples=$((samples + 1))
    [ -z "$first_rss" ] && first_rss="$rss"
    last_rss="$rss"
    [ "$rss" -gt "$peak_rss" ] && peak_rss="$rss"
  fi
  sleep "$SAMPLE_INTERVAL"
done

wait "$pid"
status=$?
echo "soak_seconds=$RUN_SECONDS samples=$samples first_rss_kib=${first_rss:-0} last_rss_kib=$last_rss peak_rss_kib=$peak_rss exit_code=$status"

if [ "$status" -ne 0 ]; then
  echo "soak target exited with non-zero status: $status" >&2
  exit "$status"
fi

if [ -n "$first_rss" ] && [ "$first_rss" -gt 0 ]; then
  limit=$(( first_rss * (100 + MAX_GROWTH_PCT) / 100 ))
  if [ "$peak_rss" -gt "$limit" ]; then
    echo "soak RSS grew beyond ${MAX_GROWTH_PCT}%: ${first_rss} KiB -> ${peak_rss} KiB" >&2
    exit 1
  fi
fi
