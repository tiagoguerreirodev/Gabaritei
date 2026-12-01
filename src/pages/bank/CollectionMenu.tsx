import { createResource, createSignal } from "solid-js";
import { api } from "../../api";
import type { CollectionId } from "../../bindings/CollectionId";
import FilterMenu from "./FilterMenu";

/** Most cadernos the menu lists at once; the search box narrows them on the backend. */
const MENU_SIZE = 100;

/** The Caderno menu: the user's cadernos with their question counts, one chosen at most. */
export default function CollectionMenu(props: {
  collectionId: CollectionId | null;
  onChange: (id: CollectionId | null) => void;
}) {
  const [search, setSearch] = createSignal("");
  const [page] = createResource(search, (text) =>
    api.collections({ search: text, contest: "", board: "", page: 0, pageSize: MENU_SIZE }),
  );
  const options = () =>
    (page.error ? [] : (page.latest?.items ?? [])).map((collection) => ({
      value: collection.id,
      label: collection.title,
      questions: collection.questions,
    }));

  return (
    <FilterMenu
      label="Caderno"
      searchLabel="Buscar caderno"
      options={options()}
      selected={props.collectionId ? [props.collectionId] : []}
      onChange={(values) => props.onChange(values.at(-1) ?? null)}
      onSearch={setSearch}
    />
  );
}
