import { render, screen } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import type { CliStatus } from "../../bindings/CliStatus";
import PiExtensions from "./PiExtensions";

function piStatus(extensionsReady: boolean): CliStatus {
  return {
    agent: "pi",
    path: "/bin/pi",
    version: "1.7.0",
    loggedIn: true,
    isPi: true,
    extensionsReady,
    message: "Pi: pronto para uso.",
  };
}

describe("Instalar extensões", () => {
  it("shows the button while a Pi extension is missing and hides it once installed", async () => {
    const calls: string[] = [];
    mockIPC((command) => {
      calls.push(command);
      if (command === "cli_test") return piStatus(false);
      if (command === "pi_install_extensions") return piStatus(true);
      return null;
    });
    const user = userEvent.setup();
    render(() => <PiExtensions />);

    await user.click(await screen.findByRole("button", { name: "Instalar extensões" }));

    expect(calls).toContain("pi_install_extensions");
    await vi.waitFor(() =>
      expect(screen.queryByRole("button", { name: "Instalar extensões" })).toBeNull(),
    );
  });

  it("shows nothing when the extensions are installed", async () => {
    mockIPC(() => piStatus(true));
    render(() => <PiExtensions />);
    await vi.waitFor(() => expect(screen.queryByText("Extensões do Pi")).toBeNull());
    expect(screen.queryByRole("button", { name: "Instalar extensões" })).toBeNull();
  });

  it("shows the error when the install fails", async () => {
    mockIPC((command) => {
      if (command === "pi_install_extensions") throw new Error("Falhou.");
      return piStatus(false);
    });
    const user = userEvent.setup();
    render(() => <PiExtensions />);
    await user.click(await screen.findByRole("button", { name: "Instalar extensões" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Falhou.");
  });
});
