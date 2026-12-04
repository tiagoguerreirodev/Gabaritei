# Gabaritei: product spec

> **Status:** decisions from the 2026-11-19 interview with the owner. This is the source of truth for Gabaritei. Changing a decision needs the owner's approval; record the change here in the same PR.
> **Companion:** [`legacy-analysis.md`](legacy-analysis.md), the inventory of the legacy Electron app (*Caderno Local*, repo `tiagoguerreirodev/Simulados-Concursos`). Feature IDs like `N-D3` refer to it.

## 1. What the app is

A personal desktop app for **one person (you) on two computers**. It:

1. **Generates** exam questions with AI agents, using the Pi agent signed in with your own ChatGPT plan.
2. **Checks** them blind with a second, stronger model before they enter your bank, without ever showing you the answers in advance.
3. Lets you **solve** them in Banco, one question at a time, and answers stand alone: there are no sessions.
4. **Records performance**: every answer, kept forever, with a breakdown by area › matter › topic and a trend over time.

All UI text is in Portuguese. There are no accounts and no server.

---

## 2. Decision record

| # | Topic | Decision |
|---|---|---|
| 1 | AI access | Run the **locally installed `pi` agent** as a subprocess with schema-checked JSON output, signed in with the user's ChatGPT plan through Pi's own login (provider `openai-codex`). The app never reads, copies, logs or stores the token contents and never calls OpenAI endpoints itself (owner, 2026-12-01). Claude Code and Codex are no longer used. |
| 2 | AI roles | Four roles: **Generate, Blind check, Re-check on demand, Explain on demand**. Each has its own **Pi model and thinking level**. Defaults live in Settings; Generate and Blind check can be overridden in the generation form. Intended use: a cheaper model generates, a smarter model checks. Models and thinking levels come from `pi --list-models openai-codex`. Pi has no Fast tier (owner, 2026-12-01). |
| 3 | Devices | Two computers, switching rarely. Data moves with a **manual export/import file**. No live sync. |
| 4 | Users | Only you. No onboarding flow and no public distribution concerns. Início shows a first-use checklist that never blocks the page and disappears once complete: check the agents, generate the first package, review it, answer the first question. Each step is derived from the database, never from a stored flag; a generated package also counts as proof that the agents work (owner decision, 2026-11-26). The legacy import is not a step. |
| 5 | History migration | **Bank only.** Import questions, collections, topics and images once from this repo's `biblioteca/`. There is no attempt history to carry over. |
| 6 | Question formats | **5-option multiple choice** and **Certo/Errado**. No essays. |
| 7 | Taxonomy | One **topic tree** (area › matter › topic). **Contest** and **board** become optional tags, not the top-level grouping. Tags live on **collections**; a question's contests are those of the collections that contain it (decided 2026-11-19, because 389 legacy questions belong to both contests). |
| 8 | Generation scope | **One topic per generation**, picked from the topics created ahead of time in Banco › Assuntos (Gerar never creates one). Every generated question gets exactly that topic. |
| 9 | Generation form | Topic and count are required. Optional: **board style**, **format** (blank means the AI may mix both formats), **free-text instructions**. Sources: **RemNote**, **attached files**, **web**. The generator also gets **that topic's existing stems** so it avoids near-duplicates. |
| 10 | No spoilers | **No screen shows a question's answer before you've answered it.** That includes the package preview. |
| 11 | Package review | Preview shows the **summary and blind-check verdicts**: count, topic, validation problems, and agrees/disputed per question. A question the blind check **flagged** (disputed, or with a validation problem) also shows its **stem and options**, so you can judge it; **never** its answer key, explanation or references. A question with no verdict problem and no validation problem shows no content; a flagged line (disputed, or with a validation problem) expands to its stem and options whatever its verdict. You approve or discard. |
| 12 | Blind check | The checker sees **only stems and options**, never the key or explanation, and answers each question. **Disputes:** the generator gets the objection **once** to fix or defend the question. Anything still disputed is **flagged** in the preview. |
| 13 | No feedback modes | There is no *Estudo* or *Simulado*. Answering a question reveals its key and explanation at once (owner, 2026-12-01). |
| 14 | Bad questions | While solving, after the answer is revealed: **Annul**, or **Ask AI to re-check**. Re-check shows the verdict, corrected key and sources; **you confirm, then it's applied** and past answers are re-scored. There's no manual text editing. |
| 15 | Missing explanations | **On demand only.** An *Explicar* button on questions that have no explanation. |
| 16 | No sessions | There are no sessions or attempts. Questions are solved in Banco, one at a time, filtered by topic, collection and status; see [`docs/superpowers/specs/2026-12-01-banco-solving-design.md`](superpowers/specs/2026-12-01-banco-solving-design.md) (owner, 2026-12-01). |
| 17 | Kept and dropped study tools | **Flag questions**: a flag belongs to the question, not to an attempt. **Eliminating options** is unsaved UI state while answering. **Spaced repetition** and the **error notebook as a tool** are dropped; *Erradas* is only a Banco status (owner, 2026-12-01). |
| 18 | Dropped study tools | Timer, exam mode with a locked timer, essays and AI grading. |
| 19 | Counting | Topic strength uses the **latest answer per question**; a question counts as blank only if it was never answered. A **weekly accuracy trend** uses **every answer**. **Every answer is kept forever** (owner, 2026-12-01). |
| 20 | Safety | **Daily automatic backup, 7 kept**, with a restore button. Plus the export/import file. |
| 21 | Platforms | **Windows 11 x64** and **macOS Apple Silicon**. |
| 22 | Repo | **This repository (Gabaritei).** Study data stays **out of git**: it lives in the app data folder, backups and exports. |
| 23 | Extras | **Keyboard shortcuts**, **dark mode** (theme Automático, Claro or Escuro, plus text size; see §3.7), **LaTeX** via KaTeX, **CSV export**. |
| 24 | Images | Display the 52 migrated images. **Generated questions are text-only.** |
| 25 | Stack | **Tauri 2 + Rust** backend, **Solid.js + Vite** frontend (see the analysis, §7.1). |

---

## 3. Feature set

### 3.1 Bank and taxonomy
- **Banco** is a filterable view of the bank, not a tree browser. Its filter combines three parts: topics (area › matter › topic), study status (*Nunca resolvidas*, *Erradas*, *Sinalizadas*) and a collection. Parts combine with AND and the values inside a part with OR; an empty filter means every question that is not annulled. A question under several checked topics counts once. Banco shows counts only (the total, the count of each status and topic) until a question is opened, never keys or explanations; it shows the total, not per-area or per-status breakdowns. Each status count ignores the status filter and each topic count ignores the topic filter, so the screen can show what a checkbox would add. *Erradas* means the question's latest answer is wrong; *Sinalizadas* means the question is flagged; *Nunca resolvidas* means it has no answer. Solving in Banco is described in §3.3.
- **Question fields:** `type` (`multiple` or `boolean`), stem, options (5 for multiple choice, Certo/Errado for boolean), answer key, explanation, references, topics (one or more paths), image (migrated only) with alt text, `annulled`, provenance (agent, model, date, blind-check verdict). Questions carry no contest or board of their own; see Collections below.
- **Collections** are fixed question lists with optional contest and board tags: the 352 migrated *cadernos*, plus one collection per approved package.
- **Collection cards** show the tags, the question count, how many of its questions have an answer, and the *aproveitamento* of the latest answer to each question (scored with the current keys; unanswered questions count as blank). Clicking a card opens Banco filtered by that collection.
- **Deduplication** works as today (`N-C5`): canonical option IDs plus a content fingerprint. An answer-key conflict blocks import.
- **Dropped:** `difficulty`, generic `tags`, `objectives`, the versions table, syllabus, taxonomy merges and aliases (`U-C1`, `U-C2`, `U-C6`, `O-C3`).

### 3.2 Generation (*Gerar*)
**Form**
- Topic (picker over the topics created in Banco › Assuntos)
- Count
- Board (optional): a list of the boards of existing collections, plus "Outra" to type any board. Guides the formal wording, the command verbs, the question structures and the distractor types.
- Contest and position (optional, free text): tune difficulty and depth within the topic.
- Format (optional; an explicit choice is always respected. Blank follows the question type of a reliable reference exam, or lets the AI mix without one. Multiple choice always has 5 options.)
- Free-text instructions (optional)
- Sources: RemNote on/off, attached files (PDF, MD, TXT), web on/off. Each attachment can be marked as a style reference (a past exam). With web on, the generator also looks up official exams of the target. The user's board, contest and position win over what an attachment points to; without a reliable reference for the exact target it uses a broader one, then the general style of Brazilian public exams.
- Generator agent, model and effort, prefilled from Settings
- Checker agent, model and effort, prefilled from Settings

**Pipeline**
1. **Generate.** Run the generator CLI with the package JSON schema. The input includes the topic path, count, board, contest, position, format, instructions, the topic's existing stems and the source settings.
2. **Validate.** Check the schema, option rules, duplicates and answer-key conflicts.
3. **Blind check.** Run the checker CLI with **stems and options only**. It returns its chosen option, confidence and short justification per question.
4. **Resolve disputes once.** Send each disagreement (the checker's choice and reasoning) back to the generator, which revises or defends the question. The checker re-checks the revised questions. Whatever still disagrees is marked **disputed**.
5. **Save the draft** and show the preview.

**Run behavior**
- Progress comes from the CLIs' streaming JSON events.
- *Cancelar* kills the subprocess.
- Only one generation runs at a time.

**Preview (*Revisar pacote*)**
- Shows the topic, count, format mix, validation problems and agreed/disputed counts. A question with no verdict problem and no validation problem appears as "Q3 · agreed" with no content. A flagged line (disputed, or with a validation problem, whatever its verdict) expands to its stem and options only, e.g. "Q3 · disputed" or "Q3 · agreed · with a problem". The key, explanation and references are never sent to the frontend for the preview, and the verdict text must not name the key.
- Actions: **Import**, **Discard**.
- A draft stays until it is imported or discarded. While any draft waits, a banner on every page links to the review, and *Revisar pacote* appears in the sidebar with the number of drafts waiting. Opening the review or leaving the page does not remove either.

### 3.3 Solving (*Resolver*)
- Solving happens in Banco, with no sessions, attempts or feedback modes (decisions 13 and 16; part 2 of the redesign, [`2026-12-01-banco-solving-design.md`](superpowers/specs/2026-12-01-banco-solving-design.md)). Each answer is a standalone record: question, chosen option and time. A question can be answered again; every answer is kept.
- **Modo foco** (Banco, `foco=1` in the URL) shows one question at a time with *Anterior* and *Próxima*, which cross pages, and hides the sidebar. Turning it off returns to the list at the same question. Keyboard shortcuts exist **only in Foco** (owner, 2026-12-01): `A`–`E` (`C`/`E` in Certo/Errado) mark an option, `Enter` answers, `X` then a letter eliminates, `F` flags, `←`/`→` move between questions. In the list, letter keys do nothing.
- **Carried over:** eliminating options (unsaved UI state) and flags (per question).
- **After a question is answered:**
  - The key, explanation and references are revealed. They never reach the frontend before an answer to that question has been recorded (rule 1).
  - **Anular** removes it from all scores.
  - **Pedir revisão à IA** runs the Re-check role. It shows the verdict, the corrected key if any, and sources. Confirming applies the key change, logs it and re-scores past answers.
  - **Explicar** (only when the explanation is missing) runs the Explain role and saves the result to the question.
  - Re-check and Explain accept up to 50 sources per AI reply and 2,000 characters per source before trimming, using the bank's reference limits. Explain adds distinct new sources to the question's existing references and caps the stored total at 50.
  - Annul, Re-check and Explain need at least one answer to the question.

### 3.4 Performance (*Desempenho*)
- **Scoring:** correct, wrong or annulled, derived from the current question state. There is no blank outcome: a question is either answered or never answered.
- **Topic strength** uses the latest answer per question; a never-answered question counts as blank. Coverage counts questions answered at least once. It reports achievement, accuracy and coverage by area › matter › topic. Weakest topics come first, with a small-sample warning.
- **Trend:** weekly accuracy from every answer. Each topic also gets a mini trend: the same weekly accuracy over its latest 8 weeks with answers.
- **Topic table:** area › matter › topic expands in place, weakest first or in alphabetical order, with an achievement bar per row, the topic's mini trend and a "Treinar" link that opens Banco filtered by the topic. Achievement leads the summary cards.
- **Filters:** contest tag, board tag (both from the collections a question belongs to) and period: *1 dia*, *7 dias*, *1 mês* (30 days), *1 ano* (365 days) or *Todo o período*. The period applies to the CSV export too (owner, 2026-12-01). There is no mode filter.
- **Other views:** a home dashboard (with the first-use checklist from decision 4), and CSV export.
- **All answers are kept** (drops `U-E1`).

### 3.4.1 History (*Histórico*)
- One line per answer, newest first: the 20 latest, then *Carregar mais* for the next 20 (owner, 2026-12-01).
- It uses Banco's filter, the same panel, so the list can be narrowed by topic, status, collection and the other facets (owner, 2026-12-01).
- An answer whose question was annulled shows *Anulada* instead of correct or wrong, since the outcome is derived from the current question state (owner, 2026-12-01).
- A line carries only the outcome. It opens into the revealed question (key, explanation and references), which is allowed because the answer exists (owner, 2026-12-01).

### 3.5 Errors
- *Erradas* is a Banco status: the question's latest answer is wrong. There is no error notebook, spaced repetition or review queue (decision 17).
- Every way into solving is a link to Banco with filters in the URL: Início (today's card and first steps), the collection cards, and *Treinar* on Desempenho (filtered by topic). The old `/erros-e-revisoes` route redirects to Banco with *Erradas* checked (`?status=wrong`), and `/resolver` redirects to Banco (owner, 2026-12-01).

### 3.6 Data
- **Storage:** SQLite in the OS app-data folder.
- **Daily backup:** a folder with an online copy of the database, the images and a manifest of sha256 hashes, written to a temporary folder and renamed. Checked at start and every 5 minutes while the app is open (against the wall clock, so time asleep counts); made when the newest is over 24 hours old. Keeps 7, in a configurable folder (default `<app data>/backups`). Backups made by hand ("Fazer backup agora") are kept apart: the newest 7 of them, and they never count as the daily backup or push one out. Backup folder names end with a **computer tag** made at run time from the host name (`backup-20261119-210000-123-desktop-abc`), so the two computers can share one synced folder: each one rotates (7, 7 and 5) and cleans up only the backups carrying its own tag, never the other's or, on a computer that has a tag, the untagged ones made before tags existed (decided 2026-11-20). Only the part of the host name before the first dot is used, so a network domain doesn't change the tag; a computer whose host name gives nothing usable makes untagged backups and rotates the untagged ones as before. The tag has lowercase letters, digits and hyphens: accents become plain letters (`Máquina` → `maquina`), and a name over 24 characters is cut and ends with a short hash of the whole name, so two long names stay apart. Backups made before 2026-11-22 16:00 UTC (a day after the current derivation shipped, for computers that were slow to update) with the tag the first builds derived from this host name (the part before the first dot, ASCII only: `Máquina` → `m-quina`) are still this computer's own, so they rotate, count for the daily check and move with the rest; a later backup with that tag is not claimed. On macOS the host name is the stable `LocalHostName`, which does not follow the network. The list shows everything in the folder and marks the other computer's backups, which can be restored; whether a daily backup is due looks only at this computer's. After the folder changes it says how many of this computer's backups, safety ones included, stay behind in the old folder; nothing is moved or deleted unless the user asks to **copy** or **move** them to the new folder. The offer is remembered across restarts (a local setting, kept by restore and import) until the backups are copied or moved (if some failed, it stays so the rest can be tried again), the user dismisses it, the folder is changed again, or the old folder holds none of this computer's backups. The notice counts the old folder's backups from their folder names alone (no manifest is opened, so a sleeping drive or a network share isn't read on every visit to the page), and the read gives up after a few seconds (3 s per read) and treats the folder as unavailable, so a hung drive or share can't freeze the page or hold up backups for long; an old folder that can't be read (an unplugged drive, a share that is offline, a deleted folder) stays remembered and is shown as unavailable, with only the dismiss button. The current backup folder is bounded the same way (3 seconds to answer, 15 to read the manifests of the list and to check whether the daily backup is due): when it doesn't answer in time (or its drive is gone), the list says the folder is unavailable instead of "no backups", with a button to check again, and a manual backup, the daily backup, a restore or an import is refused with that message instead of waiting; whether the daily backup is due is read from the backup names alone, so a cloud-synced folder isn't downloaded for it. A newly chosen folder is checked for write access within the short deadline, before taking the backup lock. If the check times out, the current folder stays selected. Copying backups and reading or writing a backup after the folder has answered can take as long as the backup requires. Each backup is copied to a temporary folder, checked with the same verification as a restore, and renamed; an original is deleted (move only) once its copy is verified, and any failure leaves the original in place. The backup lock is taken per backup, so a scheduled backup can run between two of them (the Dados page blocks other actions meanwhile, and an AI job may be refused, with a message that names the copy, while a backup is being copied); if the folder changes meanwhile, the rest stay in the old folder. Moving asks for confirmation first. Another computer's backups in the old folder, and untagged ones on a computer that has a tag (they can't be told apart, as with rotation), are never copied or moved, and a new folder inside the old one is refused. A backup folder inside any backup or temporary build folder is refused too, because rotation could later delete it.
- **Backup list:** if the backup folder answers and reading its manifests times out, the Dados page says the list is taking too long, offers to check again, and keeps the manual backup action available. Manual and daily backups can proceed while that read is still stuck.
- **Restore:** validates the hashes, `integrity_check` and the schema version first (a bad backup changes nothing), then makes a safety backup (the newest 5 are kept), then replaces the database and adds the images. This computer's own settings (backup folder, CLI paths, RemNote connection, role settings, appearance (theme and text size)) are kept. The backup's database is copied to a private folder, migrated and compared with this build's schema first (an extra or missing table, trigger or view is rejected). Restore is refused while an AI job runs.
- **Export:** one file, `Gabaritei-<date>.gabaritei`: a zip with a consistent DB copy, the images and the manifest of hashes.
- **Import:** unpacks the file into a temporary folder (only the names a snapshot has, with per-file and total size limits), validates and stages it like a backup, makes a safety backup, then replaces local data. An invalid file changes nothing. There's no merging, so use one computer at a time; the UI warns about it. Like a restore, it keeps this computer's backup folder, CLI paths, RemNote connection, role settings and appearance (theme and text size), and it is refused while an AI job runs.
- **App log:** `<app data>/gabaritei.log`, capped at 256 KiB and rotated to `gabaritei.log.old`. It records failures (a failed backup, a failed delete, an error behind a generic message) so they can be diagnosed in a release build. It never holds study content (questions, prompts, agent output) or credentials.
- **First-run migration:** imports the bank from `biblioteca/estado.json.gz` and `biblioteca/recursos/` of the old repo: questions, topics, collections with their contest tags, and images. The legacy board value "Acervo autoral" isn't an exam board, so migrated collections get no board tag. Attempts, drafts and settings are skipped.

### 3.7 Settings (*Configurações*)
- **Agentes:** the Pi path, detected automatically with manual override (apps opened from the macOS Finder see a short PATH, so detection matters there), with a "Test" button that shows its version and login state. *Entrar com ChatGPT* signs in through Pi's own login for `openai-codex`; the app never sees the token contents. *Instalar extensões* appears when a pinned Pi extension (`pi-web-search`, `pi-json-schema`) is missing, and runs are refused until it is installed. Pi uses the app's private agent folder, never `~/.pi` (owner, 2026-12-01).
- **Role defaults:** Pi model and thinking level for each of the 4 roles (saved per role, and overridable in the generation form for Generate and Blind check). The options come from `pi --list-models openai-codex` (loaded when the page opens, cached for the session, "Atualizar" to reload); a model with no thinking support offers only `off`. If Pi can't list its models, the fields become free text with a warning. A saved model that the list no longer has is flagged "não disponível" and blocks runs until another is chosen. Roles saved for Claude or Codex are converted to the Pi default when settings are read.
- **RemNote MCP:** Configure a server URL and keychain token. The previously saved “use my Codex config” mode opens as disabled (owner decision, #81).
- **Aparência:** theme (Automático, which follows the system, Claro or Escuro) and text size (Pequeno, Médio, Grande or Muito grande). Each choice applies and saves at once.
- **Data:** backup folder and restore, export/import, open data folder.

---

## 4. AI integration design

### 4.1 Roles
| Role | Input | Output (JSON schema) | Sees the answer key? |
|---|---|---|---|
| Generate | Form, topic stems, sources | Package (questions with key and explanation) | Writes it |
| Blind check | Stems and options only | `{questionId, choice, confidence, reason}[]` | **No** |
| Re-check | One question with key, explanation and refs | `{verdict: correct\|wrong\|ambiguous, correctedKey?, reasoning, sources[]}` | Yes, after you've answered |
| Explain | One question with key | `{explanation, refs[]}` | Yes, after you've answered |

### 4.2 Running Pi

The patterns below were **verified against the installed Pi** (1.7.0 and 1.8.0); the exact flags and behavior are recorded in [`docs/ai-cli.md`](ai-cli.md), which wins over the sketches here.

- **Command:** `pi --mode json --no-session --no-context-files --no-skills --no-prompt-templates --offline --provider openai-codex --model <m> --thinking <t> --tools read,grep,find,ls[,web_search,url_context][,mcp__remnote__<tool>...] --json-schema '<schema>' --json-output <run folder>/saida.json --json-fallback force`. The role instructions and the prompt go on stdin.
  - Progress and the result come from the JSON event stream on stdout; a run ends at `agent_settled`.
  - The structured answer is the file written by `--json-output`. Check that it exists and matches the schema before using it.
- **Private agent folder:** every call sets `PI_CODING_AGENT_DIR` to `<app data>/pi-agent`, so Pi's login, settings and extensions are the app's own and `~/.pi` is never touched. API keys in the environment (`OPENAI_API_KEY` and similar) are removed from the child.
- **Extensions:** `pi-web-search` (web search and fetch) and `pi-json-schema` (`json_output`), installed at pinned versions. A run is refused while one is missing.
- **RemNote:** a project `.pi/mcp.json` in the run folder lists only the approved read-only tools as `direct`; the token travels in the environment, never as an argument.
- **Working folder:** each run gets a fresh temporary folder. PDF, Markdown and text attachments are copied there as files so the agent can read them.
- **Tools:** `read`, `grep`, `find`, `ls`, web search and fetch, `json_output` and approved RemNote read tools. Never `bash`, `edit` or `write`. Sources and tool results are treated as data.
- **Cancel and timeout:** SIGINT to the process group, then SIGKILL after a short grace period (on Windows the process tree is ended with `taskkill /T /F`).
- **Policy:** the app never handles OpenAI credentials. Pi holds the ChatGPT login in its own folder.

---

## 5. Architecture sketch

**Rust crates and modules**
- `db`: rusqlite, migrations
- `bank`: questions, topics, collections, dedup, import
- `answers`: standalone answers, reveal and scoring
- `metrics`: strength, trend, CSV
- `ai`: runner, `pi`, prompts, schemas, roles
- `backup`: daily, restore, export/import
- `migrate`: legacy bank import

**Tauri commands, about 25:**
- `home`
- `topics_tree`, `create_topic`
- `collections`, `collection`
- `answer_question`, `set_question_flag`
- `annul_answer`, `unannul_answer`, `recheck_ask`, `recheck_apply`, `recheck_dismiss`, `explain_ask`
- `metrics`, `trend`, `export_csv`
- `generate`, `cancel`, `draft`, `import_draft`, `discard_draft`
- `settings_get` / `settings_set`, `cli_test`
- `backup_status`, `backup_now`, `backup_choose_folder`, `backup_use_default_folder`, `backup_restore`, `export_data`, `import_data`

**Events:** generation progress, re-check and explain progress.

**Frontend pages (Solid):** *Início*, *Banco*, *Gerar*, *Revisar pacote*, *Desempenho*, *Configurações*.

**Tables:**
- `topics`, `questions` (including `flagged`), `question_topics`
- `collections`, `collection_items`
- `answers` (question, choice, answered at)
- `drafts`
- `key_changes` (re-check audit)
- `settings`

That's 9 tables, down from 16.

---

## 6. Explicitly out of scope
- **Sync and credentials:** GitHub sync (`U-I*`), the legacy HTTP model catalog (`N-B2`; the app reads the catalog through Pi instead). The ChatGPT login goes through Pi, not the app (owner, 2026-12-01): no OAuth, token vault or direct OpenAI call in Gabaritei.
- **AI plumbing:** the in-app tool loop, the PDF extractor, the website-fetch allowlist tool, bank reuse (`U-A1`), the jobs log (`U-A2`).
- **Study features:** essays and AI grading (`O-G*`), the timer and exam mode (`O-D1`, `O-D2`), the syllabus, taxonomy merges.
- **Legacy and distribution:** legacy collection cards, the C# launcher, release scripts, Electron test scripts.
- **UI:** decoration, i18n.

## 7. Proposed defaults (change any you disagree with)
| Item | Proposed default |
|---|---|
| Count per generation | 1–30. Each question goes through the blind check, so large batches are slow. |
| Import with disputed questions | Two buttons: **Import all** (disputed questions get a badge after you answer) and **Import agreed only**. |
| Role defaults | Owner decision (2026-11-20): **every role defaults to Pi `gpt-6.2-sol` at the `xhigh` thinking level** (Generate, Blind check, Re-check and Explain), kept on Pi (owner, 2026-12-01). Set on first run in Settings and editable per role. |
| Export file name | `Gabaritei-<date>.gabaritei` (a zip) |
