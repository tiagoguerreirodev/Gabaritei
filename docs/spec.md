# Gabaritei: product spec

> **Status:** decisions from the 2026-11-19 interview with the owner. This is the source of truth for Gabaritei. Changing a decision needs the owner's approval; record the change here in the same PR.
> **Companion:** [`legacy-analysis.md`](legacy-analysis.md), the inventory of the legacy Electron app (*Caderno Local*, repo `tiagoguerreirodev/Simulados-Concursos`). Feature IDs like `N-D3` refer to it.

## 1. What the app is

A personal desktop app for **one person (you) on two computers**. It:

1. **Generates** exam questions with AI agents, using your own Claude Code and Codex subscriptions.
2. **Checks** them blind with a second, stronger model before they enter your bank, without ever showing you the answers in advance.
3. Lets you **solve** questions by collection, by topic, or from your errors and due reviews.
4. **Records performance**: every answer, kept forever, with a breakdown by area › matter › topic and a trend over time.

All UI text is in Portuguese. There are no accounts and no server.

---

## 2. Decision record

| # | Topic | Decision |
|---|---|---|
| 1 | AI access | Run the **locally installed, already-logged-in `claude` and `codex` CLIs** as subprocesses with schema-checked JSON output. The app stores **no AI credentials**. |
| 2 | AI roles | Four roles: **Generate, Blind check, Re-check on demand, Explain on demand**. Each has its own **agent (Claude or Codex), model and reasoning effort**. Defaults live in Settings; Generate and Blind check can be overridden in the generation form. Intended use: a cheaper model generates, a smarter model checks. Model and effort choices come from the CLIs (Codex lists its models, efforts and Fast tier; Claude has no list, so its model is typed), and Fast Mode is a per-role option. |
| 3 | Devices | Two computers, switching rarely. Data moves with a **manual export/import file**. No live sync. |
| 4 | Users | Only you. No onboarding flow and no public distribution concerns. Início shows a first-use checklist that never blocks the page and disappears once complete: check the agents, generate the first package, review it, finish the first attempt. Each step is derived from the database, never from a stored flag; a generated package also counts as proof that the agents work (owner decision, 2026-11-26). The legacy import is not a step. |
| 5 | History migration | **Bank only.** Import questions, collections, topics and images once from this repo's `biblioteca/`. There is no attempt history to carry over. |
| 6 | Question formats | **5-option multiple choice** and **Certo/Errado**. No essays. |
| 7 | Taxonomy | One **topic tree** (area › matter › topic). **Contest** and **board** become optional tags, not the top-level grouping. Tags live on **collections**; a question's contests are those of the collections that contain it (decided 2026-11-19, because 389 legacy questions belong to both contests). |
| 8 | Generation scope | **One topic per generation**, picked from the topics created ahead of time in Banco › Assuntos (Gerar never creates one). Every generated question gets exactly that topic. |
| 9 | Generation form | Topic and count are required. Optional: **board style**, **format** (blank means the AI may mix both formats), **free-text instructions**. Sources: **RemNote**, **attached files**, **web**. The generator also gets **that topic's existing stems** so it avoids near-duplicates. |
| 10 | No spoilers | **No screen shows a question's answer before you've answered it.** That includes the package preview. |
| 11 | Package review | Preview shows the **summary and blind-check verdicts**: count, topic, validation problems, and agrees/disputed per question. A question the blind check **flagged** (disputed, or with a validation problem) also shows its **stem and options**, so you can judge it; **never** its answer key, explanation or references. A question with no verdict problem and no validation problem shows no content; a flagged line (disputed, or with a validation problem) expands to its stem and options whatever its verdict. You approve or discard. |
| 12 | Blind check | The checker sees **only stems and options**, never the key or explanation, and answers each question. **Disputes:** the generator gets the objection **once** to fix or defend the question. Anything still disputed is **flagged** in the preview. |
| 13 | Feedback timing | **Chosen per attempt:** *Estudo* reveals the answer and explanation right after each answer. *Simulado* reveals everything at the end. |
| 14 | Bad questions | While solving, after the answer is revealed: **Annul**, or **Ask AI to re-check**. Re-check shows the verdict, corrected key and sources; **you confirm, then it's applied** and past answers are re-scored. There's no manual text editing. |
| 15 | Missing explanations | **On demand only.** An *Explicar* button on questions that have no explanation. |
| 16 | Sessions | From a **collection**, by **topic** (N questions, unseen first), or from **errors and due reviews**. |
| 17 | Kept study tools | **Eliminate options** and **flag questions**. **Error notebook** and **spaced repetition** (1/3/7/14/30/60 days). |
| 18 | Dropped study tools | Timer, exam mode with a locked timer, essays and AI grading. |
| 19 | Counting | Topic strength uses the **latest answer per question**: a blank in a newer attempt never hides an earlier answer, and a question counts as blank only if it was never answered. A **weekly accuracy trend** uses all answers. **Every attempt is kept forever**, with no 5-attempt cap. |
| 20 | Safety | **Daily automatic backup, 7 kept**, with a restore button. Plus the export/import file. |
| 21 | Platforms | **Windows 11 x64** and **macOS Apple Silicon**. |
| 22 | Repo | **This repository (Gabaritei).** Study data stays **out of git**: it lives in the app data folder, backups and exports. |
| 23 | Extras | **Keyboard shortcuts**, **dark mode** (theme Automático, Claro or Escuro, plus text size; see §3.7), **LaTeX** via KaTeX, **CSV export**. |
| 24 | Images | Display the 52 migrated images. **Generated questions are text-only.** |
| 25 | Stack | **Tauri 2 + Rust** backend, **Solid.js + Vite** frontend (see the analysis, §7.1). |

---

## 3. Feature set

### 3.1 Bank and taxonomy
- **Banco** is a filterable view of the bank, not a tree browser. Its filter combines four parts: topics (area › matter › topic), study status (*Nunca resolvidas*, *Erradas*, *Em branco*, *Revisão vencida*, *Sinalizadas*), a collection, and a past attempt (*Refazer*). Parts combine with AND and the values inside a part with OR; an empty filter means every question that is not annulled. A question under several checked topics counts once. Banco shows counts only (the total, how many are held by an open attempt, the count of each status and topic, and the number of pages), never stems, keys or explanations; it shows the total, not per-area or per-status breakdowns. Each status count ignores the status filter and each topic count ignores the topic filter, so the screen can show what a checkbox would add. The bar offers three statuses (*Nunca resolvidas*, *Erradas*, *Sinalizadas*); *Em branco* and *Revisão vencida* stay in the filter and are reached through presets such as *Revisões de hoje* (*Revisão vencida* + *Erradas*, order *Revisões primeiro*). *Sinalizadas* means flagged in the question's most recently started attempt; *Nunca resolvidas* means no response with a choice in any attempt.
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
- **Start a session from** a whole collection, or from a Banco filter (§3.1) with an order, a feedback mode (`O-F1`–`O-F3`) and a page: the matching questions, in the chosen order and without those held by an open attempt, are split into pages of 5, 10 or 20 (*Por página*, 20 by default), and the session holds the current page's questions. Page and page size live in the URL with the filters. A seed, also kept in the URL, fixes every random choice of the order (*Aleatória* and ties), so the pages of one seed never overlap. A page past the end is refused. The orders are *Nunca resolvidas primeiro* (never answered first, then least recently answered; ties at random) and *Aleatória*, always; *Revisões primeiro* (due reviews, most overdue first, then recent errors) when *Revisão vencida* is checked; and *Mais recentes primeiro* (most recent error first) when *Erradas* or *Em branco* is checked. An order the statuses don't allow is refused, never changed silently. Questions held by an unfinished attempt are left out, and a filter whose questions are all held is refused. The attempt stores its filter and is titled from it (*Refazer: …*, the topic names, the collection, or *Banco*, followed by the statuses).
- **Feedback mode per attempt:**
  - *Estudo*: choosing an option (click or letter key) only marks it; **Confirmar resposta** or `Enter` then locks it and reveals the key and explanation for that question. The mark is dropped when moving to another question.
  - *Simulado*: everything is revealed on finish. A choice is saved as soon as it is made and can still be changed or cleared, so it needs no confirmation.
- **Carried over from today:** shuffled questions and options, eliminating options, flags, the navigator, autosave, finish with a confirmation, abandon, one active attempt per collection (`N-D1`–`N-D10`, `O-D3`, `O-D4`).
- **Keyboard:** `A`–`E` (or `C`/`E`) to choose (in Estudo, `Enter` confirms), `←`/`→` to move, `X` plus a letter to eliminate, `F` to flag.
- **After a question is revealed:**
  - **Anular** removes it from all scores.
  - **Pedir revisão à IA** runs the Re-check role. It shows the verdict, the corrected key if any, and sources. Confirming applies the key change, logs it and re-scores past answers.
  - **Explicar** (only when the explanation is missing) runs the Explain role and saves the result to the question.
  - Re-check and Explain accept up to 50 sources per AI reply and 2,000 characters per source before trimming, using the bank's reference limits. Explain adds distinct new sources to the question's existing references and caps the stored total at 50.

### 3.4 Performance (*Desempenho*)
- **Scoring:** correct, wrong, blank or annulled (§3.4 of the analysis, without essays or pending grades).
- **Topic strength** uses the latest *answered* response per question, ranked by when it was answered, the same ordering as the error notebook (a later blank never hides an earlier answer; a never-answered question counts as blank). Coverage counts questions answered at least once. It reports achievement, accuracy and coverage by area › matter › topic. Weakest topics come first, with a small-sample warning.
- **Trend:** weekly accuracy from all answers. Each topic also gets a mini trend: the same weekly accuracy over its latest 8 weeks with answers.
- **Topic table:** area › matter › topic expands in place, weakest first or in alphabetical order, with an achievement bar per row, the topic's mini trend and a "Treinar" link that opens Banco filtered by the topic. Achievement leads the summary cards.
- **Filters:** contest tag, board tag (both from the collections a question belongs to), feedback mode.
- **Other views:** a home dashboard (with the first-use checklist from decision 4), and CSV export.
- **All attempts are kept** (drops `U-E1`).

### 3.5 Learning (error notebook and reviews)
- **Error notebook:** questions whose latest *answered* response is wrong (a later blank never hides an earlier wrong answer, the same blank rule as §3.4); Banco shows them through its *Erradas* status. Blanks are optional: when included, a question whose latest result is blank is listed too.
- **Spaced repetition:** a full hit moves the interval along 1 → 3 → 7 → 14 → 30 → 60 days (the first hit is 1 day, as in the legacy app). A miss resets it to 1. A blank answer counts as a miss. Only finished attempts count, and annulled questions have no review.
- **Derived state:** a review is recomputed from the question's answers against its current key, so key corrections and annulments apply to it, and it is rebuilt at startup.
- **Practice sessions** are built from the Banco status filters *Erradas*, *Em branco* and *Revisão vencida* (§3.1, §3.3) as Banco filter sessions (one page of up to 20 questions). The *Due first* order takes due reviews first (most overdue first), then recent errors, without repeats. Questions that sit in an unfinished attempt are left out of a new session, so it never repeats a question already in progress. The "due now" count (Home) still includes them, with a note saying how many are in an open attempt.

- **No page of its own:** Início and Desempenho (*Treinar*) open Banco with the filter already set (*Revisões de hoje* is the `Due` + `Wrong` status filter, due first). The old route `/erros-e-revisoes` redirects there. Attempts started before this change (`topic`, `errors`, `reviews`) keep opening with their titles.

### 3.6 Data
- **Storage:** SQLite in the OS app-data folder.
- **Daily backup:** a folder with an online copy of the database, the images and a manifest of sha256 hashes, written to a temporary folder and renamed. Checked at start and every 5 minutes while the app is open (against the wall clock, so time asleep counts); made when the newest is over 24 hours old. Keeps 7, in a configurable folder (default `<app data>/backups`). Backups made by hand ("Fazer backup agora") are kept apart: the newest 7 of them, and they never count as the daily backup or push one out. Backup folder names end with a **computer tag** made at run time from the host name (`backup-20261119-210000-123-desktop-abc`), so the two computers can share one synced folder: each one rotates (7, 7 and 5) and cleans up only the backups carrying its own tag, never the other's or, on a computer that has a tag, the untagged ones made before tags existed (decided 2026-11-20). Only the part of the host name before the first dot is used, so a network domain doesn't change the tag; a computer whose host name gives nothing usable makes untagged backups and rotates the untagged ones as before. The tag has lowercase letters, digits and hyphens: accents become plain letters (`Máquina` → `maquina`), and a name over 24 characters is cut and ends with a short hash of the whole name, so two long names stay apart. Backups made before 2026-11-22 16:00 UTC (a day after the current derivation shipped, for computers that were slow to update) with the tag the first builds derived from this host name (the part before the first dot, ASCII only: `Máquina` → `m-quina`) are still this computer's own, so they rotate, count for the daily check and move with the rest; a later backup with that tag is not claimed. On macOS the host name is the stable `LocalHostName`, which does not follow the network. The list shows everything in the folder and marks the other computer's backups, which can be restored; whether a daily backup is due looks only at this computer's. After the folder changes it says how many of this computer's backups, safety ones included, stay behind in the old folder; nothing is moved or deleted unless the user asks to **copy** or **move** them to the new folder. The offer is remembered across restarts (a local setting, kept by restore and import) until the backups are copied or moved (if some failed, it stays so the rest can be tried again), the user dismisses it, the folder is changed again, or the old folder holds none of this computer's backups. The notice counts the old folder's backups from their folder names alone (no manifest is opened, so a sleeping drive or a network share isn't read on every visit to the page), and the read gives up after a few seconds (3 s per read) and treats the folder as unavailable, so a hung drive or share can't freeze the page or hold up backups for long; an old folder that can't be read (an unplugged drive, a share that is offline, a deleted folder) stays remembered and is shown as unavailable, with only the dismiss button. The current backup folder is bounded the same way (3 seconds to answer, 15 to read the manifests of the list and to check whether the daily backup is due): when it doesn't answer in time (or its drive is gone), the list says the folder is unavailable instead of "no backups", with a button to check again, and a manual backup, the daily backup, a restore or an import is refused with that message instead of waiting; whether the daily backup is due is read from the backup names alone, so a cloud-synced folder isn't downloaded for it. A newly chosen folder is checked for write access within the short deadline, before taking the backup lock. If the check times out, the current folder stays selected. Copying backups and reading or writing a backup after the folder has answered can take as long as the backup requires. Each backup is copied to a temporary folder, checked with the same verification as a restore, and renamed; an original is deleted (move only) once its copy is verified, and any failure leaves the original in place. The backup lock is taken per backup, so a scheduled backup can run between two of them (the Dados page blocks other actions meanwhile, and an AI job may be refused, with a message that names the copy, while a backup is being copied); if the folder changes meanwhile, the rest stay in the old folder. Moving asks for confirmation first. Another computer's backups in the old folder, and untagged ones on a computer that has a tag (they can't be told apart, as with rotation), are never copied or moved, and a new folder inside the old one is refused. A backup folder inside any backup or temporary build folder is refused too, because rotation could later delete it.
- **Backup list:** if the backup folder answers and reading its manifests times out, the Dados page says the list is taking too long, offers to check again, and keeps the manual backup action available. Manual and daily backups can proceed while that read is still stuck.
- **Restore:** validates the hashes, `integrity_check` and the schema version first (a bad backup changes nothing), then makes a safety backup (the newest 5 are kept), then replaces the database and adds the images. This computer's own settings (backup folder, CLI paths, RemNote connection, role settings, appearance (theme and text size)) are kept, and reviews are rebuilt. The backup's database is copied to a private folder, migrated and compared with this build's schema first (an extra or missing table, trigger or view is rejected). Restore is refused while an AI job runs.
- **Export:** one file, `Gabaritei-<date>.gabaritei`: a zip with a consistent DB copy, the images and the manifest of hashes.
- **Import:** unpacks the file into a temporary folder (only the names a snapshot has, with per-file and total size limits), validates and stages it like a backup, makes a safety backup, then replaces local data. An invalid file changes nothing. There's no merging, so use one computer at a time; the UI warns about it. Like a restore, it keeps this computer's backup folder, CLI paths, RemNote connection, role settings and appearance (theme and text size), and it is refused while an AI job runs.
- **App log:** `<app data>/gabaritei.log`, capped at 256 KiB and rotated to `gabaritei.log.old`. It records failures (a failed backup, a failed delete, an error behind a generic message) so they can be diagnosed in a release build. It never holds study content (questions, prompts, agent output) or credentials.
- **First-run migration:** imports the bank from `biblioteca/estado.json.gz` and `biblioteca/recursos/` of the old repo: questions, topics, collections with their contest tags, and images. The legacy board value "Acervo autoral" isn't an exam board, so migrated collections get no board tag. Attempts, drafts and settings are skipped.

### 3.7 Settings (*Configurações*)
- **CLI paths:** detected automatically, with manual override. Apps opened from the macOS Finder see a short PATH, so detection matters there. Includes a "Test" button per CLI that shows its version and login state.
- **Role defaults:** agent, model, effort and Fast Mode for each of the 4 roles (Fast Mode is saved per role and can be overridden in the generation form; the checkbox is hidden for a Codex model without a Fast tier). Codex's model and effort options come from `codex debug models` (loaded when the page opens, cached for the session, "Atualizar" to reload). Claude offers no list, so its model is typed. If a CLI can't list its models, the fields become free text with a warning. A saved model that the list no longer has is flagged "não disponível" and blocks runs until another is chosen.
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

### 4.2 Running the CLIs

The patterns below were **verified against the installed CLIs** (Claude Code 2.1.329, codex-cli 0.171.0); the exact flags and behavior are recorded in [`docs/ai-cli.md`](ai-cli.md), which wins over the sketches here.

- **Claude Code:** `claude -p "<prompt>" --output-format json --json-schema '<schema>' --model <m> --permission-mode dontAsk --allowedTools "<read-only list>" --mcp-config <remnote.json> --append-system-prompt "<role instructions>"`
  - The result is in the `structured_output` field. Check that the field is present before using it.
  - Use `--output-format stream-json --verbose` for progress.
  - Don't use `--bare`, because bare mode skips the subscription login.
  - Without `--bare`, Claude Code loads `~/.claude` hooks, plugins and `CLAUDE.md`, and the working directory's `.claude/` and `.mcp.json`. Run it in an empty temporary folder, and check for a flag that limits which settings sources load.
  - The exact flag for effort still needs confirming.
- **Codex:** `codex exec - --output-schema <schema.json> -o <out.json> --json --model=<m> -c model_reasoning_effort=<e> --skip-git-repo-check --ephemeral --ignore-user-config --strict-config`
  - Runs without attachments use `--sandbox read-only` and disable shell tools.
  - Runs with attachments on macOS and Linux select a read-only permissions profile. It grants the run folder, the required part of the Codex installation, and the platform runtime paths. Shell network access is disabled. Windows keeps `--sandbox read-only` for attachments (owner decision, #81). The built-in Windows sandbox allows reads outside the run folder and can reach loopback services.
  - RemNote uses the server configured in Gabaritei and its approved read-only tools.
- **Working folder:** each run gets a fresh temporary folder. PDF, Markdown and text attachments are copied there as files so the agent can read them.
- **Tools:** file read, web search and fetch, and approved RemNote read tools. Codex's shell is enabled only for runs with attachments. The agents get no file editing tools. Sources and tool results are treated as data.
- **Cancel and timeout:** SIGINT to the process group, then SIGKILL after a short grace period (on Windows the process tree is ended with `taskkill /T /F`).
- **Policy:** the app never handles Claude or OpenAI credentials. It runs the CLI you logged into yourself. Anthropic doesn't allow third-party products to offer claude.ai login, and this app doesn't.

---

## 5. Architecture sketch

**Rust crates and modules**
- `db`: rusqlite, migrations
- `bank`: questions, topics, collections, dedup, import
- `attempts`: sessions, feedback modes, scoring
- `metrics`: strength, trend, CSV
- `learning`: errors, spaced repetition
- `ai`: runner, `claude`, `codex`, prompts, schemas, roles
- `backup`: daily, restore, export/import
- `migrate`: legacy bank import

**Tauri commands, about 25:**
- `home`
- `topics_tree`, `create_topic`
- `collections`, `collection`
- `session_start`, `attempt`, `answer`, `eliminate`, `flag`, `finish`, `abandon`
- `annul`, `recheck`, `apply_recheck`, `explain`
- `metrics`, `trend`, `export_csv`
- `learning`
- `generate`, `cancel`, `draft`, `import_draft`, `discard_draft`
- `settings_get` / `settings_set`, `cli_test`
- `backup_status`, `backup_now`, `backup_choose_folder`, `backup_use_default_folder`, `backup_restore`, `export_data`, `import_data`

**Events:** generation progress, re-check and explain progress.

**Frontend pages (Solid):** *Início*, *Banco*, *Gerar*, *Revisar pacote*, *Resolver*, *Desempenho*, *Configurações*.

**Tables:**
- `topics`, `questions`, `question_topics`
- `collections`, `collection_items`
- `attempts` (source, feedback mode)
- `responses` (snapshot, choice, eliminated, flagged, revealed_at)
- `review_state`
- `drafts`
- `key_changes` (re-check audit)
- `settings`

That's 11 tables, down from 16.

---

## 6. Explicitly out of scope
- **Sync and credentials:** GitHub sync (`U-I*`), the legacy HTTP model catalog (`N-B2`; the app reads the catalog through the Codex CLI instead). ChatGPT sign-in is **in scope, for Pi only** (owner-approved 2026-12-01): OAuth with PKCE, tokens in the OS keychain, no token vault in SQLite.
- **AI plumbing:** the in-app tool loop, the PDF extractor, the website-fetch allowlist tool, bank reuse (`U-A1`), the jobs log (`U-A2`).
- **Study features:** essays and AI grading (`O-G*`), the timer and exam mode (`O-D1`, `O-D2`), the syllabus, taxonomy merges.
- **Legacy and distribution:** legacy collection cards, the C# launcher, release scripts, Electron test scripts.
- **UI:** decoration, i18n.

## 7. Proposed defaults (change any you disagree with)
| Item | Proposed default |
|---|---|
| Count per generation | 1–30. Each question goes through the blind check, so large batches are slow. |
| Import with disputed questions | Two buttons: **Import all** (disputed questions get a badge after you answer) and **Import agreed only**. |
| Topic session order | Unseen questions first, then least recently answered, with annulled questions excluded |
| Role defaults | Owner decision (2026-11-20): **every role defaults to Codex `gpt-6.2-sol` at extra-high effort** (Generate, Blind check, Re-check and Explain). Set on first run in Settings and editable per role. |
| `Estudo` lock rule | Once revealed, a question's choice can't change |
| Export file name | `Gabaritei-<date>.gabaritei` (a zip) |
