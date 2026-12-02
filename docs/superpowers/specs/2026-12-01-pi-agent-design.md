# OpenAI subscription through the Pi agent: design

> **Superseded in part (#96).** `pi auth login` needs a terminal, so sign-in is the app's own
> OAuth in `ai/pi_auth.rs` (see AGENTS.md rule 2). The tokens live in the OS keychain through
> `Secrets`, not in Pi's `auth.json`, and login state is read from the keychain, not from
> `pi auth check`. Tasks after #96 must get the token from `Secrets` (the task that first calls
> the OpenAI API adds refresh) instead of using `pi auth login/check/logout`.

Part 4 of 4 of the 2026-12-01 redesign. It's independent of parts 1–3.

## Intent

The owner wants only the OpenAI subscription, connected through the subscription itself rather than an API key, and no longer through the Claude Code or Codex CLIs. OpenAI lists Pi ([earendil-works/pi](https://github.com/earendil-works/pi)) as an open-source "Sign in with ChatGPT" integration ([learn.chatgpt.com](https://learn.chatgpt.com/docs/sign-in-with-chatgpt)). The owner chose to use Pi as the agent, connected the standard Pi way (2026-12-01).

## Decisions (owner, 2026-12-01)

- **Agent:** Pi only. Claude Code and Codex are removed from the app (runner adapters, discovery, settings, docs).
- **Login:** Pi's standard ChatGPT subscription login (`openai-codex` provider).
- **Sources:** all three generation sources stay:
  - **RemNote** through Pi's built-in MCP;
  - **web search** through the [`pi-web-search`](https://pi.dev/packages/pi-web-search) extension, which uses the Codex provider's native search with no extra API key;
  - **attachments** through Pi's read-only file tools.
- **Structured output:** the [`@nqbao/pi-json-schema`](https://pi.dev/packages/@nqbao/pi-json-schema) extension, with `--json-schema '<schema>' --json-output <file>`. The app still validates the output file itself (agent output is untrusted).
- **Integration (approach A, chosen over B and C):** run `pi --mode json` as a **subprocess per run**, through the existing runner (fresh temp folder, no shell, process-tree cancel, progress from JSONL events).

## Approaches considered

- **A. Subprocess per run** (chosen). It fits the existing runner, its isolation and its cancellation. The cost is that Node 22+ must be installed on both computers.
- **B. A long-lived RPC process.** It saves a few startups but adds long-lived state (hangs, reconnects), and only one generation runs at a time anyway.
- **C. Node plus the Pi SDK bundled in the app.** No install is needed, but it means packaging Node per platform and a second TypeScript backend. That's far more work and more ways to fail.

## Rule changes the owner approved (record in the same PR)

- **AGENTS.md rule 2** becomes: AI runs only through the Pi agent, signed in with the user's ChatGPT plan through Pi's own login.
  - The app never reads, copies, logs or stores the token contents. Pi stores and refreshes them.
  - The app never calls OpenAI endpoints itself.
  - Agents get read-only tools only: `--tools read,grep,find,ls` plus the MCP, web-search and `json_output` tools. Never `bash`, `edit` or `write`.
  - The blind check never receives the key or explanation.
- **Spec:** decision 1 changes, and so do §2 decision 2 (roles now pick a Pi model and thinking level), §3.7 and §4.2. §6 changes too: "ChatGPT OAuth" moves out of *out of scope* (the app doesn't implement OAuth itself; Pi does).
- **`docs/ai-cli.md`:** rewrite for Pi, recording the flags as verified.

## Design (my calls, for the owner to check)

- **Private agent dir:** the app runs Pi with `--agent-dir <app data>/pi-agent` (or `PI_CODING_AGENT_DIR`), never the user's `~/.pi`. It holds `auth.json`, `mcp.json`, the installed extensions and `web-search.json`. This keeps the app independent of the user's own Pi config (as the CLAUDE.md note requires for agent config).
  - The folder is **excluded from backups and exports**.
  - Restore and import keep it, like other per-computer settings.
- **Settings › IA:**
  - Pi path detection with an override, as today.
  - Node version check.
  - *Entrar com ChatGPT*, which runs `pi auth login openai-codex` with the private agent dir. That opens the browser; Pi handles PKCE and the loopback callback.
  - Login state from `pi auth check --provider openai-codex --json --no-refresh`.
  - *Sair*, which runs `pi auth logout`.
- **Extensions:** installed into the private agent dir with pinned versions (`pi install npm:pi-web-search@1.7.0`, `npm:@nqbao/pi-json-schema@0.1.1`) by an *Instalar extensões* action, and checked by *Testar*. They're third-party code that runs with read access, which is why the versions are pinned.
- **RemNote MCP:** the app writes `mcp.json` in the private agent dir with the configured URL. The bearer token is passed as an env var on the child process (`"Authorization": "Bearer ${REMNOTE_TOKEN}"`) from the keychain, never written to disk.
- **Roles:**
  - Each of the 4 roles picks a model and thinking level (`off` … `max`).
  - Model options come from `pi --list-models openai-codex`, cached per session with *Atualizar*, as with Codex today.
  - Fast Mode is dropped unless Pi exposes it. The builder checks.
  - **Defaults (owner, 2026-12-01):** every role defaults to `gpt-6.2-sol` at thinking `xhigh`.
  - **Existing role settings are converted, not reset (owner):** a Codex role keeps its model and maps its effort to the matching thinking level. A Claude role, which has no OpenAI model, gets the default above.
- **Run:**
  - `pi --mode json --no-session --provider openai-codex --model <m> --thinking <t> --tools read,grep,find,ls --json-schema '<schema>' --json-output <run>/out.json -p '<prompt>'`.
  - The `--no-mcp` flag or the web-search extension is toggled per run, following the source settings (the builder verifies how to disable a single extension per run).
  - Stop reading on `agent_settled`, then read and validate `out.json`.
- **Schema size:** the JSON schema goes inline as a flag. On Windows, check command-line length limits. If they bite, the builder raises it with the owner instead of working around it.

## Verified against Pi's docs (2026-12-01)

- MCP is **built in** (stdio or streamable HTTP; `--no-mcp` disables it), configured in `mcp.json` in the agent dir. Headers accept `${VAR}`. Source: `packages/coding-agent/docs/mcp.md`.
- `pi auth login <provider>` signs in and exits; `--no-browser` exists for headless. `pi auth check --provider openai-codex --json` and `pi auth logout` exist. Source: `docs/subscriptions.md` and `docs/cli.md`.
- The `pi` on the dev Linux box (`/usr/sbin/pi`) is a different tool, so detection must check `pi --version` output, not just the name.

## Risks

- **Terms of service:** a community Pi extension warns that subscription use could be limited by OpenAI. OpenAI's open-source plan-usage docs target "open-source and locally hosted apps". This is a personal local app using Pi, which seems covered but isn't stated. The owner accepted this direction.
- **Extension maturity:** `pi-json-schema` is v0.1.1 with few downloads, and its retry behavior on a validation failure isn't documented. Mitigation: the app validates the output itself and reports the error, as today.
- **Platform:** neither extension documents Windows support. Run the macOS and Windows checks before release.

## Left to the builder

- Verify every flag against the installed `pi --help` before relying on it (AGENTS.md "Check the flags first").
- How to test with a fake `pi` executable that prints canned JSONL and writes `out.json`.
- How the removal of Claude and Codex code is split into commits.
