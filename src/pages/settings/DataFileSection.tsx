import { Show, createSignal } from "solid-js";
import { api } from "../../api";
import ConfirmModal from "../../components/ConfirmModal";
import { showSuccess } from "../../components/toasts";
import type { ActionRunner } from "../../actions";

/** Moves the study data between computers with one file. */
export default function DataFileSection(props: {
  /** Shared with the backup section, so only one action runs at a time. */
  busy: ActionRunner;
  /** Called after an import replaced the data, so the app shows the imported state. */
  onImported?: () => void;
}) {
  // Read once: these are plain objects and functions, not something that changes.
  // eslint-disable-next-line solid/reactivity
  const { busy, onImported } = props;
  const [confirming, setConfirming] = createSignal(false);

  const exportData = () =>
    busy.run(async () => {
      if (await api.exportData()) showSuccess("Arquivo de dados salvo.");
    });

  const importData = () =>
    busy.run(
      async () => {
        const imported = await api.importData();
        setConfirming(false);
        if (imported) {
          showSuccess("Dados importados.");
          if (onImported) onImported();
          else window.location.reload();
        }
      },
      () => setConfirming(false),
    );

  return (
    <section class="card card-wide" aria-labelledby="data-file-title">
      <h2 id="data-file-title">Levar os dados para outro computador</h2>
      <p class="muted">
        Exporte um arquivo com todas as suas questões, tentativas e imagens e importe-o no outro
        computador. Não há sincronização: <strong>use um computador de cada vez</strong>. Quem
        importa fica exatamente com o que está no arquivo, e o que havia antes é substituído.
      </p>
      <p class="actions">
        <button
          type="button"
          class="btn"
          disabled={busy.active()}
          onClick={() => void exportData()}
        >
          Exportar dados…
        </button>
        <button
          type="button"
          class="btn"
          disabled={busy.active()}
          onClick={() => setConfirming(true)}
        >
          Importar dados…
        </button>
      </p>
      <Show when={confirming()}>
        <ConfirmModal
          title="Importar dados?"
          confirmLabel="Escolher arquivo e importar"
          busyLabel="Importando…"
          danger
          busy={busy.active()}
          dismissBlocked={busy.active()}
          onClose={() => setConfirming(false)}
          onConfirm={() => void importData()}
        >
          <p>
            Todos os dados deste computador serão substituídos pelos do arquivo. Não há mistura dos
            dois: o que só existe aqui será perdido.
          </p>
          <p class="muted">
            Antes de substituir, o Gabaritei guarda uma cópia dos dados atuais na pasta de backups,
            e ela aparece na lista, para voltar atrás se for preciso. Um arquivo inválido não altera
            nada.
          </p>
        </ConfirmModal>
      </Show>
    </section>
  );
}
