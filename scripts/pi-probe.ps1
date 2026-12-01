# Probe the real Pi CLI (gabaritei#94). Uses a scratch agent dir, never ~/.pi.
# Usage: scripts/pi-probe.ps1 [-Pi pi] [-AgentDir <dir>] [-Model <id>]
# Env: GABARITEI_PI_PROBE_DIR   scratch agent dir to reuse (default: a new temp dir)
#      GABARITEI_PI_PROBE_MODEL model id (default gpt-6.2-sol, the plan's default; pick one
#                               from the --list-models output below if it is not listed)
# Redaction: string fields (text, delta, ...) and flat tool-call arguments/args objects.
# First run: log in once with the printed command (needs a terminal), then run again.
param(
  [string]$Pi = "pi",
  [string]$AgentDir = $env:GABARITEI_PI_PROBE_DIR,
  [string]$Model = $(if ($env:GABARITEI_PI_PROBE_MODEL) { $env:GABARITEI_PI_PROBE_MODEL } else { "gpt-6.2-sol" })
)
$ErrorActionPreference = "Stop"

if (-not $AgentDir) { $AgentDir = Join-Path ([IO.Path]::GetTempPath()) ("pi-probe-" + [guid]::NewGuid().ToString("N")) }
New-Item -ItemType Directory -Force $AgentDir | Out-Null
$env:PI_CODING_AGENT_DIR = $AgentDir
Remove-Item Env:OPENAI_API_KEY, Env:ANTHROPIC_API_KEY, Env:ANTHROPIC_AUTH_TOKEN -ErrorAction SilentlyContinue

Write-Output "== pi --version"; & $Pi --version
Write-Output "== agent dir: $AgentDir"

& $Pi install npm:@nqbao/pi-json-schema@0.1.1 | Out-Null
& $Pi install npm:pi-web-search@1.7.0 | Out-Null

& $Pi auth check --provider openai-codex --json --no-refresh
if ($LASTEXITCODE -ne 0) {
  Write-Output "Not logged in. Run: `$env:PI_CODING_AGENT_DIR='$AgentDir'; $Pi auth login openai-codex"
  Write-Output "Then rerun with: -AgentDir '$AgentDir'"
  exit 1
}

Write-Output "== pi --list-models openai-codex"
& $Pi --list-models openai-codex

$Work = Join-Path ([IO.Path]::GetTempPath()) ("pi-probe-run-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force $Work | Out-Null
Set-Location $Work
$Schema = '{"type":"object","properties":{"ok":{"type":"boolean"}},"required":["ok"]}'
# Quotes inside an argument need escaping when a native command receives them on Windows PowerShell.
$SchemaArg = $Schema.Replace('"', '\"')
$StderrFile = Join-Path $Work "stderr.txt"

Write-Output "== one tiny run (model text redacted)"
$Pattern = '("(text|delta|content|thinking|partialJson|errorMessage|finalError|error)":)"([^"\\]|\\.)*"'
# Windows PowerShell 5.1 turns each redirected native stderr line into an ErrorRecord, which
# "Stop" would make fatal (Pi prints a loader warning on stderr every run).
$ErrorActionPreference = "Continue"
'Call json_output with {"ok": true}.' |
  & $Pi --mode json --no-session --no-context-files --provider openai-codex --model $Model `
    --thinking low --tools "read,grep,find,ls" --json-schema $SchemaArg `
    --json-output (Join-Path $Work "out.json") 2> $StderrFile |
  ForEach-Object {
    $Line = [regex]::Replace($_, $Pattern, '$1"<redacted>"')
    [regex]::Replace($Line, '("(arguments|args)":)\{[^{}]*\}', '$1"<redacted>"')
  }
Write-Output "pi exited with $LASTEXITCODE"

Write-Output "== stderr line count: $((Get-Content $StderrFile | Measure-Object -Line).Lines)"
Write-Output "== out.json present: $(Test-Path (Join-Path $Work 'out.json'))"
