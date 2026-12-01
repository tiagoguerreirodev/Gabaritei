# Windows silent update installer: design

Date: 2026-11-30 · Status: approved by the owner (2026-11-30)

## Intent

Updating Gabaritei on Windows means downloading the new `.exe` from the GitHub Release and running
it. Today the Tauri NSIS installer finds the old version and asks whether to uninstall it first.
The preselected answer runs the full uninstaller, which unpins and deletes the Start menu and
desktop shortcuts. The app disappears and taskbar or Start pins are lost.

The owner wants an update to need **no input**: detect the installed version, replace it in place,
keep the shortcuts and pins, and reopen the app. The owner also wants the uninstaller's "apagar dados
do app" checkbox gone, because one click there deletes the database, the images and (in the default
folder) the backups.

## Goals

- Running a **newer** installer over an installed Gabaritei: no questions. A small window shows
  only the progress bar. A running Gabaritei is closed without asking. Files are replaced in place,
  shortcuts and pins are kept, and Gabaritei reopens on the new version.
- The uninstaller has no "apagar dados do app" checkbox and never deletes the app-data folders,
  not even with `/DELETEAPPDATA`.
- One `.exe` per release, as today.

## Non-goals

- In-app auto-update (Tauri `updater` plugin). The app stays offline. It can come later.
- macOS: a `.dmg` drag-and-replace already keeps the Dock icon.
- First install, same-version reinstall and downgrade keep Tauri's current wizard and questions.
- Restoring pins lost by earlier updates. The owner re-pins once.

## Anti-goals

- Any path where updating can delete study data.
- A template that silently drifts from the Tauri CLI that compiles it.

## Approaches considered

| Approach | Trade-off | Outcome |
|---|---|---|
| Custom NSIS template (`bundle.windows.nsis.template`) | Full control, small marked patch. Must be re-synced when the Tauri CLI is bumped. | **Chosen by the owner** |
| Hooks file (`installerHooks`) that relaunches the installer with `/P /UPDATE /R` | No template copy, but a trick that depends on template internals, and it can't remove the checkbox. | Rejected |
| Tauri `updater` plugin (in-app update, like LearnHarness's `electron-updater`) | No template, but the app goes online and needs a signing key. Doesn't change running the `.exe` by hand. | Rejected for now |
| `.cmd` next to the `.exe` that passes the update flags | Two files, a terminal window, and SmartScreen distrust. Can't remove the checkbox. | Rejected |
| electron-builder `oneClick` (what LearnHarness uses) | Only packages Electron apps. | Not applicable |

## Design

1. **Template source.** Copy `crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi` from the
   `tauri-cli-v2.12.6` tag, the exact CLI version in `package-lock.json`, to
   `src-tauri/windows/installer.nsi`. The template must match the bundler that compiles it:
   `main` upstream has already split it into include files and is not compatible. Point
   `bundle.windows.nsis.template` at it.
2. **Patch, each hunk marked `; GABARITEI:`** so a re-sync is a short diff:
   - In `.onInit`, after the existing-install lookup: if an installed version exists, the installer
     is **newer** (same semver compare the template already uses) and the run isn't silent,
     set `PassiveMode = 1` and `UpdateMode = 1`. Tauri's own code then skips the wizard pages and
     the reinstall page, closes a running app without asking, keeps the shortcuts and pins, and
     closes the window at the end.
   - In `.onInstSuccess`: also relaunch the app when the update mode was entered automatically,
     because the stock code only relaunches on `/R`.
   - Uninstaller: remove the `un.ConfirmShow` checkbox, the `/DELETEAPPDATA` parsing and the
     app-data deletion block.
3. **Drift guard.**
   - Pin `@tauri-apps/cli` to the exact version in `package.json` (`2.12.6`, not `^2`).
   - The template header records that version.
   - A Vitest test fails when the header and the locked CLI version differ, so a CLI bump can't
     ship with a stale template.
   - The header lists the re-sync steps.
4. **Docs.** README "Install": updates are automatic over an older version, and uninstalling keeps
   the data. `docs/spec.md` doesn't cover the installer, so it has no change.

## Verification

- Linux CI can't compile NSIS. The *Release build* workflow, dispatched on the branch, builds the
  installer as an artifact. The owner tests on Windows 11:
  1. Update from the installed 0.9.0 with Gabaritei pinned and **open**: no questions, progress bar
     only, the app closes, reopens on the new version, and the pins stay.
  2. Run the same installer again (same version): Tauri's normal reinstall page.
  3. Uninstall from Configurações › Aplicativos: no checkbox, and
     `%APPDATA%\io.github.tiagoguerreirodev.gabaritei` stays.
  4. Fresh install on a clean user profile (optional): the normal wizard.
- Repo checks: `npm test` (the drift test), lint, typecheck.

## Left to the builder

- Exact placement of the `.onInit` hunk relative to the template's existing version lookup.
- Wording of the template header and the README lines.

## Tracking

Owner decision: tracked in Kanzo, not GitHub issues. Each task is planned by its own agent before
starting, with a check per step.

| Task | Delivery | Waits on |
|---|---|---|
| gabaritei#66 | Own copy of the 2.12.6 template (no behavior change), CLI pin, drift test | — |
| gabaritei#67 | Silent update over an older install | #66 |
| gabaritei#68 | Uninstaller without the app-data checkbox | #66 |
| gabaritei#69 | Owner tests on Windows 11 (human task) | #67, #68 |
