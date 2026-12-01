import { render, screen } from "@solidjs/testing-library";
import { describe, expect, it } from "vitest";
import type { CollectionSummary } from "../../bindings/CollectionSummary";
import CollectionCard from "./CollectionCard";

const collection: CollectionSummary = {
  id: "c-1",
  title: "TRF5 2024",
  kind: "imported",
  contest: "TRF5",
  board: "FGV",
  questions: 30,
  createdAt: "2026-11-11T00:00:00.000Z",
  answered: 12,
  achievement: 0.5,
};

describe("CollectionCard", () => {
  it("links_to_banco_filtered_by_its_caderno_without_a_resolver_button", () => {
    render(() => <CollectionCard collection={collection} />);
    expect(screen.getByRole("link", { name: /TRF5 2024/ })).toHaveAttribute(
      "href",
      "#/banco?caderno=c-1",
    );
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.queryByText(/Resolver|Continuar/)).toBeNull();
  });

  it("shows_the_answered_count_and_achievement", () => {
    render(() => <CollectionCard collection={collection} />);
    expect(screen.getByText("12 de 30 respondidas · aproveitamento 50%")).toBeVisible();
  });
});
