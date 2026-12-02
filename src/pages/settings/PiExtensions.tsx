import { Show, createResource, createSignal } from "solid-js";
import { api } from "../../api";
import type { CliStatus } from "../../bindings/CliStatus";
import { errorMessage } from "../../components/states";

/** Installs the pinned Pi extensions. Shown only when Pi is installed and one is missing. */
export default function PiExtensions() {
  // A failed probe shows nothing: the Testar buttons report the problem.
  const [status, { mutate }] = createResource<CliStatus | undefined>(() =>
    api.cliTest("pi").catch(() => undefined),
  );
  const [installing, setInstalling] = createSignal(false);
  const [problem, setProblem] = createSignal<string | null>(null);

  const missing = () => {
    const current = status();
    return current?.isPi === true && current.version !== null && !current.extensionsReady;
  };

  const install = async () => {
    setProblem(null);
    setInstalling(true);
    try {
      mutate(await api.piInstallExtensions());
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setInstalling(false);
    }
  };

  return (
    <Show when={missing() || problem()}>
      <div class="settings-row">
        <span>Extensões do Pi</span>
        <Show when={missing()}>
          <button type="button" class="btn" disabled={installing()} onClick={() => void install()}>
            {installing() ? "Instalando…" : "Instalar extensões"}
          </button>
        </Show>
        <Show when={problem()}>
          {(message) => (
            <p class="error settings-status" role="alert">
              {message()}
            </p>
          )}
        </Show>
      </div>
    </Show>
  );
}
