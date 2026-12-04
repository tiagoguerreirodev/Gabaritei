# Pi: verified flags

How Gabaritei runs `pi`, the only agent (spec §4.2, AGENTS.md rule 2; owner, 2026-12-01). Everything
here was checked against the installed Pi, not only `--help`.

- Verified with **Pi 1.7.0** and **1.8.0** (see the sections below).
- The app never reads, copies, logs or stores Pi's token contents, and never calls OpenAI endpoints.
  Login state comes from Pi's own `pi auth check`.
- Tests never call a real Pi. They use fake executables (`src-tauri/src/ai/runner/tests.rs`).
- Code: `src-tauri/src/ai/` (`runner`, `pi`, `pi_extensions`, `catalog`, `discovery`).

## Common

| Topic | What we do |
|---|---|
| Spawning | No shell. `Command` with an argument list. Stdout and stderr are piped. |
| Prompt | Written to **stdin**, then stdin is closed. This keeps answer keys out of the process list and avoids argument length limits. |
| Working folder | A fresh temp folder per run (`gabaritei-run-*`), deleted afterwards. It holds `anexos/` (attachments copied in) and the run's output file. |
| API keys | `OPENAI_API_KEY` and similar variables are removed from the child's environment, so Pi can't silently bill an API key instead of the user's login. |
| Cancel / timeout | Unix: `SIGINT` to the process group, a grace period (3 s), then `SIGKILL` to the group, always, to catch children. Windows: `taskkill /T /F`. Default timeout 20 min. |
| Progress | Only fixed pt-BR labels ("Lendo as fontes…"), never model text, so a generation can't leak a question through progress events. |
| Discovery | Override from settings, then `PATH`, then `~/.local/bin`, npm, bun, volta, cargo, Windows npm folders, `/opt/homebrew/bin`, `/usr/local/bin`. Finder-launched apps have a short `PATH`. Pi is told apart from the Debian `pi` by `pi auth --help`. |
| Version | `pi --version`. |
| Login state | `pi auth check --provider openai-codex --no-refresh` (exit 0 = logged in). |

## Pi (`pi`) — verified for the redesign (#93)

Verified on 2026-12-01 on Linux with **Pi 1.7.0** (`@earendil-works/pi-coding-agent`, Node >= 22.19),
installed with `npm install -g --ignore-scripts @earendil-works/pi-coding-agent --prefix <scratch>`,
plus `pi-web-search@1.7.0` and `@nqbao/pi-json-schema@0.1.1` installed with `pi install` into a
scratch agent dir. **No ChatGPT login was available**, so nothing that needs a model reply was run.
Items marked **unknown** wait for the owner's probe run (#94, `scripts/pi-probe.sh` / `.ps1`).
Sources: `pi --help`, `pi <command> --help`, the docs shipped in the package, the extensions'
source, and small runs without credentials.

Warning: the `pi` that Debian ships (`/usr/bin/pi`, `--version` prints `1.6.1`) is not Pi. A
version check alone can't tell them apart; use a command only Pi has (`pi auth --help`).

1. **Agent dir.** Both exist: env `PI_CODING_AGENT_DIR` and flag
   `--agent-dir <dir>` ("Config directory for settings, auth, and resources (overrides
   PI_CODING_AGENT_DIR)"). With the env var set to a scratch dir, `pi auth check|logout`,
   `pi install` and `pi list` all used it (`auth.json`, `settings.json`, `npm/` appeared there).
   `pi mcp` reads `<agent dir>/mcp.json` per its help ("Reads ~/.pi/agent/mcp.json"), which is
   `~/.pi/agent` only by default; running `pi mcp` against the scratch dir: **unknown**. Set the
   env var for every call; `--agent-dir` on the subcommands was not checked.
2. **Prompt input.** Piped stdin is accepted and "prepended to the first prompt" (`cli.md`); a
   run with piped stdin and `-p` reached the provider stage. Positional messages and `@file`
   also work. Use `--` before a prompt that starts with `-`. Whether a prompt of 100 KB on
   stdin works end to end: **unknown** (needs login). Windows argument limit: not measured; keep
   the prompt on stdin, as the app does.
3. **`--mode json`.** JSONL, one object per LF-terminated line, stdout only (diagnostics on
   stderr). First record is `{"type":"session","version":3,"id","timestamp","cwd"}`. Then:
   `agent_start`, `turn_start`, `message_start|message_end {message}`,
   `message_update {usage, assistantMessageEvent}` (nested `text_start|text_delta|text_end`,
   `thinking_*`, `toolcall_start|toolcall_delta|toolcall_end`), `tool_execution_start|update|end
   {toolCallId, toolName, args, result, isError, durationMs}`, `turn_end {message, toolResults}`,
   `agent_end {messages, willRetry}`, then **`agent_settled {aborted}`**, the real end.
   Also `auto_retry_start|end`, `compaction_start|end`, `queue_update`, `entry_appended`,
   `session_info_changed`, `thinking_level_changed`. **Failures:** no dedicated `error` record
   at session level. A provider failure is an assistant `message_end` whose message has
   `stopReason` `error`/`aborted` (and an error text); `auto_retry_end` has `success:false` and
   `finalError`. A run without credentials printed `No API key found for openai-codex.` on
   stdout after the session header and exited **1**. The exact failure record shape: **unknown**.
4. **Tools.** `--tools` is an allowlist of names or `*` patterns; per its help it "keeps MCP
   tools unless an entry starts with `mcp__`". Extension tools are registered by name
   (`web_search`, `url_context` from pi-web-search; `json_output` from the schema
   extension); whether `--tools read,grep,find,ls` still exposes them: **unknown** (needs a
   model run to see the tool list). `--exclude-tools <names>` is a denylist that "applies to all
   tools, MCP tools included", so web off for one run is `--exclude-tools web_search,url_context`.
   `--no-extensions` also exists but would drop `json_output` too (explicit `-e <path>` still
   loads). `--no-mcp` turns MCP off for a run.
5. **MCP allowlist: possible, no escalation needed.** Per-server `exposure` and per-tool
   `toolExposure` in `mcp.json` (exact names or `*` patterns, exact wins):
   `{"mcpServers":{"remnote":{"url":"http://127.0.0.1:7788/mcp","headers":{"Authorization":
   "Bearer ${REMNOTE_TOKEN}"},"exposure":"hidden","toolExposure":{"search_docs":"direct"}}}}`
   makes only `search_docs` reachable (`mcp__remnote__search_docs`). `${NAME}` is read from
   the process environment. `--tools read,grep,find,ls,mcp__remnote__search_docs` narrows it
   further. Not run against a real server: **unknown** whether a hidden tool is really
   rejected at call time; check in #94 or with `pi mcp list`. Server names allow only
   letters, digits, `_`, `-`. By default MCP tools are `codemode` exposure (reached through a
   `codemode` tool, which runs scripts), so use `direct`.
6. **`--json-schema`.** Inline JSON string only: the extension runs `JSON.parse` on the flag
   value (no file form). `--json-output <path>` is where the validated JSON is written; it
   needs `--json-schema`, and without it the extension stays inactive. `--json-fallback`:
   `best-effort` (default), `force`, `none`. The `json_output` tool is meant to be the agent's
   last action. Behavior against a real run: **unknown**. The extension prints a loader
   warning on stderr ("Host-provided extension packages must be declared in peerDependencies")
   that does not block the run.
7. **`pi --list-models openai-codex`.** The argument is a fuzzy search, not a provider filter.
   There is no documented JSON option. Without a login it prints "No models available. Use
   /login ..." and exits **0**. Output format with a login: **unknown**.
8. **Model and thinking.** `--provider <name> --model <pattern>` (provider needs `--model`),
   `--thinking off|minimal|low|medium|high|xhigh|max`, and the shorthand `--model id:level`.
   A Fast tier: nothing in the help, docs or settings of 1.7.0: **unknown**, probably absent.
9. **Auth.** `pi auth login <provider> [--api-key] [--no-browser]`, `logout <provider>`,
   `check [--provider p] [--json] [--no-refresh]`, `print-api-key`, `print-bearer-token`.
   - `check` without credentials: `{"status":"not_ready","provider":"openai-codex","reason":
     "credentials_not_configured"}`, exit **1** (help: ready=0, not_ready=1, invalid=2).
   - `logout` without credentials: "No stored credentials for OpenAI Codex. ..." exit **0**.
   - **`login` needs an interactive terminal.** From a child with no TTY, with or without
     `--no-browser`, it prints `"pi auth login <provider> [--api-key] [--no-browser]" requires an
     interactive terminal` and exits **1**. The plan's Task 3 cannot run login as a plain
     piped child; it needs a pseudo-terminal, or a terminal window the user completes. Whether
     login opens the browser once it has a TTY: **unknown**.
10. **Windows spawn.** npm installs `pi` with a `pi.cmd` shim; the package `bin` is
    `dist/bundle/cli.js`. Not run on Windows: **unknown**. Plan: the same as
    `ai/codex/install.rs`, which maps a `.cmd` shim back to the package's script and runs it
    with `node` (no shell), because Rust refuses newlines in batch-file arguments and
    `cmd.exe` caps lines at 8191 characters. Pi needs Node >= 22.19.
11. **Extensions.** `pi install npm:<pkg>@<ver>` with the env var set installed into
    `<agent dir>/npm/node_modules` and wrote the exact spec to `<agent dir>/settings.json`
    (`"packages": ["npm:pi-web-search@1.7.0", ...]`). `pi list` prints "User packages:" with each
    spec and its path, exit 0. `pi-json-schema` pulled 88 packages and npm blocked two install
    scripts (harmless here).

Other facts worth keeping:

- **Pi extensions (#97).** `src-tauri/src/ai/pi_extensions.rs` pins `npm:pi-web-search@1.7.0` and
  `npm:@nqbao/pi-json-schema@0.1.1`. `missing` reads `pi list` and looks for each exact spec line
  (another version counts as missing); `install` runs `pi install <spec>` for each missing one.
  Both run with `PI_CODING_AGENT_DIR` set. Settings › Agentes shows *Instalar extensões* only when
  one is missing, and a Pi run is refused until they are installed.

- **Running jobs (#98).** `src-tauri/src/ai/pi.rs` builds the arguments: `--mode json --no-session
  --no-context-files --no-skills --no-prompt-templates --offline --provider openai-codex --model <m>
  --thinking <t>`, `--tools read,grep,find,ls` (plus `web_search,url_context` when web is on; with
  web off they are also named in `--exclude-tools`), `--json-schema <inline> --json-output
  <run folder>/saida.json --json-fallback force`. The instructions and prompt go on stdin. The env
  carries `PI_CODING_AGENT_DIR` (the app's agent folder) and, with RemNote, `REMNOTE_TOKEN`.
  Without RemNote the run passes `--no-approve --no-mcp`. With it, the run folder gets a project
  `.pi/mcp.json` (server `remnote`, `Authorization: Bearer ${REMNOTE_TOKEN}`, `exposure: hidden`,
  `toolExposure` `direct` only for the approved read-only tools) and the run passes `--approve`,
  because Pi reads a project `mcp.json` only in a trusted folder (checked with `pi mcp list`). The
  allowlist names them `mcp__remnote__<tool>`. Not verified against a live RemNote server. The
  owner's probe (#94, Pi 1.8.0) showed that `--tools read,grep,find,ls` leaves `json_output` out of the
  tool list, yet `out.json` was written, so `--json-fallback force` is what produces the file.
  `--thinking` takes the effort name as is (`ultra` is converted to `max` when settings are read); Fast has no equivalent and is
  ignored. The cost is the sum of `usage.cost.total` over assistant `message_end` events.
  Failure: an assistant `message_end` with `stopReason` `error` or `aborted` (text assumed in
  `errorMessage`: **unverified**), or `auto_retry_end` with `success:false`; a missing login
  prints `No API key found for openai-codex.` and exits 1.
- **Event stream fixture (#94, Pi 1.8.0, ChatGPT login, model text redacted).** One line per event;
  the `session` and system `message_start`/`message_end` records, which list the tools and
  carry the system prompt, are shortened here:

  ```jsonl
  {"type":"session","version":3,"id":"<id>","timestamp":"2026-12-04T01:15:42.503Z","cwd":"<run folder>"}
  {"type":"agent_start"}
  {"type":"turn_start"}
  {"type":"message_start","message":{"role":"system","content":"<redacted>","toolsAdded":["read","grep","find","ls"]}}
  {"type":"message_end","message":{"role":"system","content":"<redacted>","toolsAdded":["read","grep","find","ls"]}}
  {"type":"message_start","message":{"role":"user","content":[{"type":"text","text":"<redacted>"}]}}
  {"type":"message_end","message":{"role":"user","content":[{"type":"text","text":"<redacted>"}]}}
  {"type":"message_start","message":{"role":"assistant","content":[],"provider":"openai-codex","model":"gpt-6.2-sol","stopReason":"pending"}}
  {"type":"message_update","usage":{"totalTokens":0},"assistantMessageEvent":{"type":"text_start","contentIndex":0}}
  {"type":"message_update","usage":{"totalTokens":0},"assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"<redacted>"}}
  {"type":"message_update","usage":{"totalTokens":0},"assistantMessageEvent":{"type":"text_end","contentIndex":0,"content":"<redacted>"}}
  {"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"<redacted>"}],"usage":{"input":1637,"output":28,"totalTokens":1665,"cost":{"total":0.003554,"totalFromProvider":false}},"stopReason":"stop","rawStopReason":"completed","durationMs":2425}}
  {"type":"turn_end","message":{"role":"assistant","stopReason":"stop"},"toolResults":[]}
  {"type":"agent_end","messages":["<system, user and assistant messages>"],"willRetry":false}
  {"type":"agent_settled","aborted":false}
  ```

  `--list-models openai-codex` printed `provider model context max-out thinking images` columns,
  with models such as `gpt-6.2-sol` (272K) and `gpt-6.1-terra` (500K); stderr had one line.

- Use `--no-session` so runs write nothing to the agent dir, `--no-context-files` so the temp
  folder's `AGENTS.md`/`CLAUDE.md` can't leak in, and `--offline` to skip startup network work.
- **Roles on Pi (#99).** `src-tauri/src/ai/catalog/pi.rs` runs `pi --list-models openai-codex` with
  the agent dir and reads the table by its header (`provider`, `model`, `thinking`), keeping rows
  of that provider. The #94 probe recorded the columns (`provider model context max-out
  thinking images`); only a full verbatim listing is missing as a fixture. A model with `thinking no` offers only `off`; the others
  offer every level (`off`, `minimal`, `low` … `max`, 1:1 with `--thinking`). Pi has no Fast tier,
  so the checkbox is hidden. `load_roles` converts saved Codex roles to Pi (`ultra` → `max`) and
  Claude roles to the default, writing the result back once.
- **Finding Pi (#95).** The version can't tell Pi from the Debian `pi` (the real Pi 1.6.1 and Debian's
  both print `1.x.y`), so discovery runs `pi auth --help` and requires `pi auth login` in the
  output. Login state is `pi auth check --provider openai-codex --no-refresh` (exit 0 = logged
  in). Every call sets `PI_CODING_AGENT_DIR` to `<app data>/pi-agent`; backups never include it.
- Always set the agent dir: the default is `~/.pi/agent`, which the app must never use.
- Pi reads provider API keys from the environment (`OPENAI_API_KEY`, ...): remove them from the
  child's environment.

## Failures

- A missing login prints `No API key found for openai-codex.` and exits 1. A provider failure is an
  assistant `message_end` with `stopReason` `error` or `aborted`, or an `auto_retry_end` with
  `success:false`. The runner maps a login problem to `NotLoggedIn`; any other failure becomes
  `Failed` with the exit code.
- Pi's own error text is **never** shown to the user (after a generation it could contain a
  question or its key); only the exit code and a fixed hint for known cases are kept.
- Models are passed as `--model <m>` after `--provider`, never built into another flag.

## Windows (issue #49)

Checked by the `rust-test-windows` CI job (`windows-latest`) with batch-file fake CLIs:

- **`.cmd` shims work.** A `.cmd` fake given the real argument list (JSON schema with quotes) runs
  and returns its answer. A real Pi install maps its `pi.cmd` shim back to the package script and
  runs it with `node` (Pi §10).
- **Long, multi-line text never travels as an argument.** Rust refuses newlines in the arguments of
  batch files and `cmd.exe` caps a command line at 8191 characters. The instructions and prompt go
  on stdin; the schema is the only large argument left (compact JSON, no newlines; a test keeps all
  arguments under 4,000 characters in total).
- **Timeout and cancel end the whole tree.** `taskkill /PID <pid> /T /F` removes a child started
  with `start /b` as well as the batch process.
- **Discovery** tries `<name>.exe` then `<name>.cmd` in each folder.
- CI runs `cargo test --lib` only, with `GABARITEI_TEST_MANIFEST=1` (see `src-tauri/build.rs`):
  without a Common Controls v6 manifest the Windows test executable dies at startup with
  `STATUS_ENTRYPOINT_NOT_FOUND`.

Still to check by hand on the Windows 11 machine: a real Pi run end to end from the installed app
(login probe, generation, blind check).

## RemNote check on Windows 11 (#54)

On 2026-11-25, Gabaritei 0.3.0 connected to a real local server named `remnote` at
`http://127.0.0.1:7788/mcp`. An unauthenticated MCP initialize request returned HTTP 401.
After the owner saved the token in Settings, **Testar conexão** succeeded and the app displayed
the result of `tools/list`. The app sends its bearer token with each request.

The list contained `find_edited_docs`, `find_quotes`, `get_user_info`, `list_commands`,
`load_skill`, `read_daily_docs`, `read_docs`, `read_docs_raw`, `read_folders_raw`,
`read_open_documents`, `search_docs`, `see_context` and `see_text_around_rem`. That check used the
earlier Codex runner; RemNote through Pi is not verified against a live server (Pi §5, #98).

## ChatGPT login (owner, 2026-12-01)

The login goes through Pi, not the app. `pi auth login openai-codex` needs an interactive terminal
(Pi §9), and it stores the token in the app's private agent folder (`PI_CODING_AGENT_DIR`). The app
only asks `pi auth check` whether it is logged in.
