import type { CollectionSummary } from "../../bindings/CollectionSummary";
import { formatPercent } from "../../format";
import { bancoHref, emptyFilter } from "./filterUrl";

/** A caderno: its tags, how much of it was answered, and a link to Banco filtered by it. */
export default function CollectionCard(props: { collection: CollectionSummary }) {
  const tags = () => [props.collection.contest, props.collection.board].filter(Boolean).join(" · ");

  return (
    <a
      class="card"
      href={bancoHref({ filter: { ...emptyFilter, collectionId: props.collection.id } })}
    >
      <h3>{props.collection.title}</h3>
      <p>{tags()}</p>
      <p>
        {props.collection.answered} de {props.collection.questions} respondidas · aproveitamento{" "}
        {formatPercent(props.collection.achievement)}
      </p>
    </a>
  );
}
