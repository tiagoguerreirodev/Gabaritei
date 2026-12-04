# Local AI CLIs: verified flags

How Gabaritei runs `claude` and `codex` (spec §4.2, AGENTS.md rule 2). Everything here was checked
against the installed CLIs with real runs, not only `--help`.

- Verified on 2026-11-20 with **Claude Code 2.1.329** and **codex-cli 0.171.0**.
- The app never reads, copies, logs or stores the CLIs' credential files. Login state comes from
  each CLI's own status command.
- Tests never call a real CLI. They use fake executables (`src-tauri/src/ai/runner/tests.rs`).
- Code: `src-tauri/src/ai/` (`runner`, `claude`, `codex`, `discovery`).

## Common to both

| Topic | What we do |
|---|---|
| Spawning | No shell. `Command` with an argument list. Stdout and stderr are piped. |
| Prompt | Written to **stdin**, then stdin is closed. This keeps answer keys out of the process list and avoids argument length limits. |
| Working folder | A fresh temp folder per run (`gabaritei-run-*`), deleted afterwards. It holds `schema.json` and `anexos/` (attachments copied in). |
| API keys | `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `OPENAI_API_KEY` and `CODEX_API_KEY` are removed from the child's environment, so a CLI can't silently bill an API key instead of the user's login. |
| Cancel / timeout | Unix: `SIGINT` to the process group, a grace period (3 s), then `SIGKILL` to the group, always, to catch children. Windows: `taskkill /T /F`. Default timeout 20 min. |
| Progress | Only fixed pt-BR labels ("Lendo as fontes…"), never model text, so a generation can't leak a question through progress events. |
| Effort names | `low`, `medium`, `high`, `xhigh`, `max` work on both. |
| Discovery | Override from settings, then `PATH`, then `~/.local/bin`, `~/.claude/local`, npm, bun, volta, cargo, Windows npm/WinGet folders, `/opt/homebrew/bin`, `/usr/local/bin`. Finder-launched apps have a short `PATH`. |
| Version | `<cli> --version`. |
| Login state | `claude auth status` prints JSON with `loggedIn`. `codex login status` exits 0 only when logged in. |

## Claude Code (`claude -p`)

```
claude -p --output-format stream-json --verbose --json-schema '<schema>'
  --model <m> --effort <low|medium|high|xhigh|max>
  --setting-sources "" --strict-mcp-config [--settings '{"fastMode":true}']
  --tools "Read,Grep,Glob[,WebSearch,WebFetch]"
  --allowedTools "Read(./**),Grep(./**),Glob(./**)[,WebSearch,WebFetch][,mcp__remnote__<tool>...]"
  --permission-mode dontAsk --no-session-persistence --disable-slash-commands
  [--mcp-config mcp.json]
  [--append-system-prompt-file <config folder>/instrucoes.md]  # role instructions; prompt on stdin
```

- **Structured output:** the last `{"type":"result"}` event has `structured_output` (the answer),
  `is_error`, `total_cost_usd` and `result` (the text). No `structured_output` means invalid.
- **Schema dialect:** Claude Code 2.1.331 rejects an explicit Draft 2020-12 declaration.
  The Claude runner omits the top-level `$schema` from its CLI argument. The same checker schema
  with its local `$defs` references returned structured output with this version. Codex's schema
  file keeps the declaration.
- **Isolation (verified):** the `system`/`init` event lists `tools` as only `Glob`, `Grep`, `Read`
  and `StructuredOutput`, no user plugins (only built-in ones) and no MCP servers. `--setting-sources ""`
  stops `~/.claude` and the project's settings and hooks from loading. Run in the temp folder, so no
  project `CLAUDE.md` or `.mcp.json` is found.
- **Not `--bare`:** bare mode reads only `ANTHROPIC_API_KEY`, skipping the subscription login.
- **Events used:** `system`/`init`, `assistant` (`tool_use` names), `result`.
- **RemNote:** `mcp.json` with an `http` server and an `Authorization: Bearer` header, written (mode
  0600) in a **separate** temp folder, not under the working directory, so the agent's file tools
  (scoped to the run folder) can't read the token. Deleted after the run. The token is never an
  argument.
- **File scope (verified):** `Read(./**)` lets the agent read inside the run folder only. A read of a
  file outside it is denied (`permission_denials` lists it).
- **RemNote tools are an allowlist:** only the exact tool names the user approved in Configurações
  are allowed (`mcp__remnote__<tool>`), never the whole server and never a name-pattern denylist.
  With no approved tools the agent gets no RemNote tools.

## Codex (`codex exec`)

```
codex exec - --output-schema schema.json -o saida.json --json
  --sandbox read-only --skip-git-repo-check --ephemeral --ignore-rules --strict-config
  -m <model> -c model_reasoning_effort=<e> -c web_search=<live|disabled>
  [-c service_tier="priority"]
  [--ignore-user-config] [--disable shell_tool --disable unified_exec]
  [-c mcp_servers.remnote.url="<url>" -c mcp_servers.remnote.bearer_token_env_var="GABARITEI_REMNOTE_TOKEN"
   -c mcp_servers.remnote.enabled_tools='["<tool>",...]']
```

- **Stdin matters:** `codex exec` prints "Reading additional input from stdin..." and **waits for
  stdin to close** even when a prompt is given. Always close stdin (we write the prompt and close).
- **Structured output:** `-o` writes the last message, which is the schema-conforming JSON. The
  `Package` schema from `schemars` is accepted as is (verified with a real run).
- **Events (`--json`, JSONL):** `thread.started`, `turn.started`, `item.started`/`item.completed`
  (`item.type`: `agent_message`, `reasoning`, `command_execution`, `web_search`, `mcp_tool_call`),
  `turn.completed` (with `usage`), `turn.failed` and `error` (with a message). Codex reports no cost.
- **Models:** `codex debug models` prints `{"models":[...]}` (it does not accept `--strict-config`). Per
  model the app reads `slug` (the `-m` value), `display_name`, `visibility` (`list` or `hide`; hidden
  ones are not offered), `default_reasoning_level`, `supported_reasoning_levels[].effort` and
  `service_tiers[]`. The rest, including long prompt text, is ignored. Effort names seen: `low`,
  `medium`, `high`, `xhigh`, `max` and `ultra` (Codex only). The app defaults to **`gpt-6.2-sol`**
  with **`xhigh`**.
- **The model-list probe is not an isolated run:** `codex debug models` runs without a run folder, a
  prompt or attachments (stdin closed, no shell, output capped at 8 MiB, killed after 20 s). It reads no
  credential file and sends no prompt.
- **Fast Mode (Codex):** every model reports a `priority` tier named "Fast"; a non-empty
  `service_tiers` means the model supports it. `-c service_tier="priority"` is accepted by
  `codex exec --strict-config` and a made-up key is rejected, but the value is not validated and
  the events do not show which tier served a request, so **the effect is unobserved**.
- **Fast Mode in the app:** a role's `fast` flag adds exactly one of the two arguments above, and
  only when it is on; with it off the argument lists are unchanged. The app never records Fast Mode
  use. For a listed Codex model without a Fast tier the app refuses the run; Claude and unreadable
  lists are never refused (support is unknown).
- **Fast Mode (Claude):** `--settings '{"fastMode":true}'` turns it on with `--setting-sources ""`
  in place (`system`/`init` `fast_mode_state` becomes `on` for Opus and stays `off` for Sonnet).
  Without extra usage on the account the `result` event reports `off` with
  `fast_mode_disabled_reason: extra_usage_disabled`. Claude has no command that lists models.
  See `docs/superpowers/specs/2026-11-21-catalog-spike-findings.md`.
- **Web search:** `-c web_search=live` or `disabled`, as the generation form asks. It can be
  combined with attachments and RemNote (owner decision, 2026-11-20: nothing in the notes is
  secret).
- **`--strict-config`:** makes Codex fail on an unknown `-c` key instead of ignoring it (verified:
  `mcp_servers.<name>.enabled_tools` is accepted, a made-up key is rejected). The RemNote tool
  allowlist uses `enabled_tools`.
- **User config:** Job runs always pass `--ignore-user-config` and `--ignore-rules`.
  Codex still uses its existing login. RemNote uses an explicit server URL, keychain token and
  tool allowlist. The retired “use my Codex config” setting loads as disabled, with no URL or
  approved tools carried into the replacement mode.
- **Shell without attachments:** `--sandbox read-only --disable shell_tool --disable unified_exec`.
  Attachments (PDF, Markdown and text) are staged as files in `anexos/`. The app uses Codex's shell
  to read them. Attachment runs use `approval_policy="never"` and limit the shell subprocess's
  environment inheritance to core variables.
- **macOS and Linux attachment profile:** The app selects a unique permissions profile via
  `-c default_permissions="<name>"`, without `--sandbox`. The inline
  `permissions.<name>.filesystem` table grants read access to `:minimal`, the absolute run
  directory and the resolved Codex runtime. The profile disables shell network access.
  macOS also denies both physical Seatbelt scratch directories (`/private/tmp` and
  `/private/var/tmp`). The app resolves standalone executables and Homebrew symlinks and finds
  the native binary behind an npm launcher. Packaged binaries may need their own runtime folder
  for bundled tools and helpers. A loose binary gets a read grant for that file only.
  Neither the user's home nor `CODEX_HOME` is granted. An unresolvable installation or failed
  profile run stops with an error.
- **Platform defaults on codex-cli 0.172.0:** Linux Bubblewrap's `:minimal` provides the system
  runtime (including `/usr`, `/etc`, `/proc` and `/dev`). Directory traversal needed to reach
  the granted paths can expose ancestor metadata. On macOS, `:minimal` gives Seatbelt access to
  parts of the system libraries and framework directories, standard tools under `/bin` and
  `/usr/bin`, and platform configuration and device handles. It can also read applications
  under `/Applications`. The pinned
  [Linux runtime paths](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/linux-sandbox/src/bwrap.rs)
  and [Seatbelt rules](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/sandboxing/src/seatbelt_read_only_platform_defaults.sbpl)
  describe the platform runtime access in full.
- **Verification:** codex-cli 0.172.0 read a staged attachment and denied an outside canary,
  writing in the run folder and a loopback connection using the Linux CLI under WSL2 and on a
  hosted Apple Silicon macOS 15 runner. The macOS profile also denied reads and writes in both scratch
  directories. Linux scratch writes stayed in the private mount and left no file on the host.
  A separately invoked `exec --strict-config` accepted the settings and rejected an unknown
  config key. These probes used synthetic files and no model calls.
  [Hosted verification](https://github.com/tiagoguerreirodev/Gabaritei/actions/runs/45533386319).
- **Windows attachment fallback (owner decision, #81):** Use the existing `--sandbox read-only`.
  It permits reads outside the run folder. The narrower profile was refused on Windows 11:
  the unelevated backend required the elevated backend on a native Windows 11 Pro host and
  on the hosted Windows 11 ARM64 runner. The hosted elevated backend required effective
  `:root` read permission. The app does not grant that permission to the named profile or
  change the system sandbox setup. On native Windows 11 Pro, the built-in read-only sandbox
  let the shell read the staged attachment and outside synthetic canary and connect to a
  loopback listener. It blocked a write in the run folder.
- **RemNote token:** passed in the CLI process's environment
  (`GABARITEI_REMNOTE_TOKEN`), never as an argument.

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
   the prompt on stdin, like Claude and Codex.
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
  child's environment, as for the other CLIs.

## Failures

- A login problem shows up as a non-zero exit with a message such as "Not logged in" or an
  `error`/`turn.failed` event (Codex), or an `is_error` result (Claude). The runner maps those to
  `NotLoggedIn`; any other non-zero exit becomes `Failed` with the exit code and the last error line.
- The CLI's own error text is **never** shown to the user (after a generation it could contain a
  question or its key); only the exit code and a fixed hint for known cases (usage limit,
  overloaded service) are kept.
- Models are passed as `--model=<m>` so a value can never be read as another flag.
- Not checked: the exact wording of every login failure (both CLIs were logged in during
  verification). The runner matches several phrases; tests cover them with fakes.

## Windows (issue #49)

Checked by the `rust-test-windows` CI job (`windows-latest`) with batch-file fake CLIs:

- **`.cmd` shims work.** A `claude.cmd` given the real argument list (JSON schema with quotes) and
  a codex `.cmd` run and return their answers.
- **Long, multi-line text never travels as an argument.** Rust refuses newlines in the arguments of
  batch files and `cmd.exe` caps a command line at 8191 characters. The role instructions went in
  a long `--append-system-prompt` argument, so they now go through
  `--append-system-prompt-file <config folder>/instrucoes.md` (a temp folder outside the run folder, so the agent's file tools can't list it) (verified with the real `claude` 2.1.329: the file is honored in `-p` mode).
  The prompt is on stdin; the schema is the only large argument left (compact JSON, no newlines;
  a test keeps all arguments under 4,000 characters in total).
- **Timeout and cancel end the whole tree.** `taskkill /PID <pid> /T /F` removes a child started
  with `start /b` as well as the batch process.
- **Discovery** tries `<name>.exe` then `<name>.cmd` in each folder.
- CI runs `cargo test --lib` only, with `GABARITEI_TEST_MANIFEST=1` (see `src-tauri/build.rs`):
  without a Common Controls v6 manifest the Windows test executable dies at startup with
  `STATUS_ENTRYPOINT_NOT_FOUND`.

Still to check by hand on the Windows 11 machine, with the real CLIs:

- A real `claude` / `codex` run end to end from the installed app (login probe, generation, blind check).

## Manual native app pass (#55)

The 2026-11-24 pass used the Gabaritei 0.3.0 native Linux debug build with the frontend embedded,
Claude Code 2.1.331, Codex CLI 0.172.0 and a temporary app data directory containing synthetic
questions only. Both CLIs used their existing logins.

1. **Generate and dispute.** Codex generated one Certo/Errado question. The initial Claude check
   failed before inference because of the schema dialect declaration (#198). With the compatibility
   build, the check was retried after setting the synthetic draft's key to a known wrong option
   in the temporary database. Claude disagreed, Codex revised the question, and Claude accepted
   the revision on the second check. The saved verdict was `fixed` and marked as objected.
2. **Preview and import.** *Revisar pacote* showed one question and the *corrigida e conferida*
   verdict, with the question content and answer details hidden. *Importar tudo* added the
   question to a generated collection and closed the draft.
3. **Re-check while solving.** A separate synthetic question had a known wrong key and a blank
   explanation. In Study mode the AI actions appeared after confirming the answer. Codex
   proposed the correct option. The stored key and audit history changed on applying the proposal,
   and Resolver re-scored the answer from incorrect to correct.
4. **Explain while solving.** *Explicar* called Codex, displayed an explanation in Resolver and
   persisted it to the question.

The initial schema failure appeared as a generic CLI exit code in the preview. The preview
also used plural labels for counts of one. This live pass covers Linux. RemNote verification
is tracked separately in #54.

### Live RemNote check on Windows 11 (#54)

On 2026-11-25, Gabaritei 0.3.0 connected to a real local server named `remnote` at
`http://127.0.0.1:7788/mcp`. An unauthenticated MCP initialize request returned HTTP 401.
After the owner saved the token in Settings, **Testar conexão** succeeded and the app displayed
the result of `tools/list`. The app sends its bearer token with each request.

The list contained `find_edited_docs`, `find_quotes`, `get_user_info`, `list_commands`,
`load_skill`, `read_daily_docs`, `read_docs`, `read_docs_raw`, `read_folders_raw`,
`read_open_documents`, `search_docs`, `see_context` and `see_text_around_rem`.
We selected `search_docs` in Settings and enabled RemNote on a one-question generation. The
prompt requested one search for a synthetic marker. With Codex CLI 0.172.0 as generator, the
app displayed **Consultando o RemNote…** and then **O pacote ficou pronto.** The package remained
a draft.

The Claude Code run remains pending. Gabaritei reported that its Windows CLI was missing when
we selected Claude Code for the same test.

## Pi: ChatGPT sign-in by the app (owner-approved 2026-12-01)

`pi auth login` needs an interactive terminal (see Pi §9 above), so the app does not run it. The
app signs in itself, as the legacy app did (`N-B1`), in `src-tauri/src/ai/pi_auth.rs`:

- Authorization code with PKCE (S256) and a loopback redirect `http://127.0.0.1:<port>/auth/callback`;
  3-minute timeout; a request with a wrong `state` gets a 400 and is ignored.
- `client_id=dynamic_agent_client` with `agent_name_hint=Gabaritei`; the redirect returns the real
  `client_id`. Scope `openid profile email offline_access resource.invoke
  chatgpt.tokens.use.direct`, `resource=https://api.openai.com/v1`.
- The ID token comes straight from the token endpoint over TLS, so only its `iss`, `aud` and
  `nonce` are checked, not the signature. Tokens without every scope, or an `sk-` access token, are
  refused.
- Tokens are one JSON entry in the OS keychain (`chatgpt-login`). Logout deletes the entry; it does not revoke remotely.
- **Not verified against the live service** (no ChatGPT account available to the agent that wrote
  it): the flow follows the legacy app and the learnharness project. Try it once by hand.
