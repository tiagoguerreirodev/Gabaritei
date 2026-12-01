#!/usr/bin/env bash
# Probe the real Pi CLI (gabaritei#94). Uses a scratch agent dir, never ~/.pi.
# Usage: scripts/pi-probe.sh [path-to-pi]
# Env: GABARITEI_PI_PROBE_DIR   scratch agent dir to reuse (default: a new temp dir)
#      GABARITEI_PI_PROBE_MODEL model id (default gpt-6.2-sol, the plan's default; pick one
#                               from the --list-models output below if it is not listed)
# Redaction: string fields (text, delta, ...) and flat tool-call arguments/args objects.
# First run: log in once with the printed command (needs a terminal), then run again.
set -euo pipefail

PI="${1:-pi}"
AGENT_DIR="${GABARITEI_PI_PROBE_DIR:-$(mktemp -d "${TMPDIR:-/tmp}/pi-probe.XXXXXX")}"
export PI_CODING_AGENT_DIR="$AGENT_DIR"
unset OPENAI_API_KEY ANTHROPIC_API_KEY ANTHROPIC_AUTH_TOKEN

echo "== pi --version"; "$PI" --version
echo "== agent dir: $AGENT_DIR"

"$PI" install npm:@nqbao/pi-json-schema@0.1.1 >/dev/null
"$PI" install npm:pi-web-search@1.7.0 >/dev/null

if ! "$PI" auth check --provider openai-codex --json --no-refresh; then
  echo "Not logged in. Run: PI_CODING_AGENT_DIR=$AGENT_DIR $PI auth login openai-codex"
  echo "Then rerun with: GABARITEI_PI_PROBE_DIR=$AGENT_DIR $0 $PI"
  exit 1
fi

echo "== pi --list-models openai-codex"
"$PI" --list-models openai-codex

WORK="$(mktemp -d "${TMPDIR:-/tmp}/pi-probe-run.XXXXXX")"
cd "$WORK"
SCHEMA='{"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"]}'

echo "== one tiny run (model text redacted)"
echo 'Call json_output with {"ok": true}.' | "$PI" --mode json --no-session --no-context-files \
  --provider openai-codex --model "${GABARITEI_PI_PROBE_MODEL:-gpt-6.2-sol}" --thinking low \
  --tools read,grep,find,ls --json-schema "$SCHEMA" --json-output "$WORK/out.json" \
  2>"$WORK/stderr.txt" \
  | sed -E -e 's/("(text|delta|content|thinking|partialJson|errorMessage|finalError|error)":)"([^"\\]|\\.)*"/\1"<redacted>"/g' \
    -e 's/("(arguments|args)":)\{[^{}]*\}/\1"<redacted>"/g' \
  || echo "pi exited with $?"

echo "== stderr line count: $(wc -l <"$WORK/stderr.txt")"
echo "== out.json present: $([ -f "$WORK/out.json" ] && echo yes || echo no)"
