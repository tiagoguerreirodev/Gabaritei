import { render, screen, waitFor } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it } from "vitest";
import ChatgptLogin from "./ChatgptLogin";

describe("Entrar com ChatGPT", () => {
  it("shows Entrar com ChatGPT when logged out and Sair when logged in", async () => {
    mockIPC(() => false);
    const loggedOut = render(() => <ChatgptLogin />);
    expect(await screen.findByRole("button", { name: "Entrar com ChatGPT" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Sair" })).toBeNull();
    loggedOut.unmount();

    mockIPC(() => true);
    render(() => <ChatgptLogin />);
    expect(await screen.findByRole("button", { name: "Sair" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Entrar com ChatGPT" })).toBeNull();
  });

  it("waits for the browser, can be cancelled, and shows Sair once the login is saved", async () => {
    const calls: string[] = [];
    let loggedIn = false;
    let finishLogin: () => void = () => {};
    mockIPC((command) => {
      calls.push(command);
      if (command === "pi_logged_in") return loggedIn;
      if (command === "pi_login") {
        return new Promise((resolve) => {
          finishLogin = () => {
            loggedIn = true;
            resolve(null);
          };
        });
      }
      return null;
    });
    const user = userEvent.setup();
    render(() => <ChatgptLogin />);

    await user.click(await screen.findByRole("button", { name: "Entrar com ChatGPT" }));
    expect(await screen.findByText("Conclua o login no navegador…")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(calls).toContain("pi_login_cancel");

    finishLogin();
    expect(await screen.findByRole("button", { name: "Sair" })).toBeInTheDocument();
  });

  it("shows the error when the login fails", async () => {
    mockIPC((command) => {
      if (command === "pi_logged_in") return false;
      // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
      return Promise.reject({ message: "Login cancelado." });
    });
    const user = userEvent.setup();
    render(() => <ChatgptLogin />);

    await user.click(await screen.findByRole("button", { name: "Entrar com ChatGPT" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Login cancelado.");
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Entrar com ChatGPT" })).toBeEnabled(),
    );
  });
});
