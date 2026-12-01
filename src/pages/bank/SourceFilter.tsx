import { Show, createResource, createSignal } from "solid-js";
import { api } from "../../api";
import type { CollectionId } from "../../bindings/CollectionId";
import Modal from "../../components/Modal";
import CollectionPicker from "./CollectionPicker";

/** The caderno filter. */
export default function SourceFilter(props: {
  collectionId: CollectionId | null;
  onCollection: (id: CollectionId | null) => void;
}) {
  const [picking, setPicking] = createSignal(false);
  const [collection] = createResource(
    () => props.collectionId,
    (id) => api.collection(id),
  );
  const collectionTitle = () => (collection.error ? "Caderno" : (collection()?.title ?? "…"));

  return (
    <fieldset class="filter-group">
      <legend class="label">Caderno</legend>
      <Show
        when={props.collectionId}
        fallback={
          <span>
            <button type="button" class="btn" onClick={() => setPicking(true)}>
              Escolher caderno
            </button>
          </span>
        }
      >
        <Chip
          text={collectionTitle()}
          removeLabel="Remover caderno"
          onRemove={() => props.onCollection(null)}
        />
      </Show>
      <Show when={picking()}>
        <Modal title="Escolher caderno" onClose={() => setPicking(false)}>
          <CollectionPicker
            onPick={(picked) => {
              setPicking(false);
              props.onCollection(picked.id);
            }}
          />
        </Modal>
      </Show>
    </fieldset>
  );
}

function Chip(props: { text: string; removeLabel: string; onRemove: () => void }) {
  return (
    <span>
      <span class="filter-chip">
        <span class="filter-chip-text">{props.text}</span>
        <button
          type="button"
          class="filter-chip-remove"
          aria-label={props.removeLabel}
          onClick={() => props.onRemove()}
        >
          ✕
        </button>
      </span>
    </span>
  );
}
