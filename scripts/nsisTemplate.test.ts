import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");

const RESYNC_HINT = "Re-sync src-tauri/windows/installer.nsi following the steps in its header.";

describe("Windows NSIS template", () => {
  const lock = JSON.parse(read("../package-lock.json"));
  const cliVersion: string = lock.packages["node_modules/@tauri-apps/cli"].version;
  const template = read("../src-tauri/windows/installer.nsi");

  it("is copied from the Tauri CLI version the lockfile installs", () => {
    const templateVersion = /^; Tauri CLI version: (\S+)$/m.exec(template)?.[1];
    expect(templateVersion, RESYNC_HINT).toBe(cliVersion);
  });

  it("is the template the bundler is configured to use", () => {
    const config = JSON.parse(read("../src-tauri/tauri.conf.json"));
    expect(config.bundle.windows.nsis.template).toBe("windows/installer.nsi");
  });

  it("never deletes the app-data folders on uninstall", () => {
    const code = template
      .split("\n")
      .filter((line) => !line.trimStart().startsWith(";"))
      .join("\n");
    expect(code).not.toMatch(/RmDir\s+\/r\s+"\$(LOCAL)?APPDATA/i);
    expect(code).not.toMatch(/DeleteAppData|ConfirmShow|ConfirmLeave|deleteAppData/);
  });
});
