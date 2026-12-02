import { Show, createResource, createSignal, onCleanup } from "solid-js";
import { api } from "../../api";
import { errorMessage } from "../../components/states";

/** Sign in to ChatGPT for Pi, in the browser. The app never sees the password. */
export default function ChatgptLogin() {
  const [loggedIn, { mutate }] = createResource(() => api.piLoggedIn());
  const [waiting, setWaiting] = createSignal(false);
  const [problem, setProblem] = createSignal<string | null>(null);

  /** `undefined` while loading or when reading the state failed. */
  const known = () => (loggedIn.error ? undefined : loggedIn());
  const shownProblem = () => problem() ?? (loggedIn.error ? errorMessage(loggedIn.error) : null);

  // Leaving Settings must not leave the backend waiting for a login nobody can cancel.
  onCleanup(() => {
    if (waiting()) void api.piLoginCancel();
  });

  const signIn = async () => {
    setProblem(null);
    setWaiting(true);
    try {
      await api.piLogin();
      mutate(await api.piLoggedIn());
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setWaiting(false);
    }
  };

  const signOut = async () => {
    setProblem(null);
    try {
      await api.piLogout();
      mutate(false);
    } catch (error) {
      setProblem(errorMessage(error));
    }
  };

  return (
    <div class="settings-row">
      <span>Pi (ChatGPT)</span>
      <Show
        when={!waiting()}
        fallback={
          <>
            <span class="muted">Conclua o login no navegador…</span>
            <button type="button" class="btn" onClick={() => void api.piLoginCancel()}>
              Cancelar
            </button>
          </>
        }
      >
        <Show
          when={known() === true}
          fallback={
            <button
              type="button"
              class="btn"
              disabled={known() === undefined}
              onClick={() => void signIn()}
            >
              Entrar com ChatGPT
            </button>
          }
        >
          <span class="settings-status ok">Conectado.</span>
          <button type="button" class="btn" onClick={() => void signOut()}>
            Sair
          </button>
        </Show>
      </Show>
      <Show when={shownProblem()}>
        {(message) => (
          <p class="error settings-status" role="alert">
            {message()}
          </p>
        )}
      </Show>
    </div>
  );
}
