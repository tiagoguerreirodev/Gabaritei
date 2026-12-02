import { describe, expect, it } from "vitest";
import { bancoHref, bancoSearch, emptyBancoState, emptyFilter, parseBanco } from "./filterUrl";
import type { BancoState } from "./filterUrl";

describe("Banco URL state", () => {
  it("round_trips_every_field", () => {
    const state: BancoState = {
      filter: {
        topicIds: [3, 5],
        statuses: ["wrong", "correct", "flagged"],
        collectionId: "c-1",
      },
      areas: ["Direito", "Português, língua"],
      matters: ["Direito › Constitucional"],
    };
    expect(parseBanco(bancoSearch(state))).toEqual(state);
  });

  it("drops_unknown_values", () => {
    const parsed = parseBanco({ status: "wrong,bogus", assuntos: "3,x,-1" });
    expect(parsed).toEqual({
      filter: { ...emptyFilter, topicIds: [3], statuses: ["wrong"] },
      areas: [],
      matters: [],
    });
  });

  it("old status and retry parameters are dropped", () => {
    const parsed = parseBanco({
      status: "blank,due,unseen",
      tentativa: "a-1",
      ordem: "dueFirst",
      modo: "exam",
      pagina: "3",
      porpagina: "10",
      semente: "42",
    });
    expect(parsed).toEqual({
      filter: { ...emptyFilter, statuses: ["unseen"] },
      areas: [],
      matters: [],
    });
  });

  it("omits_empty_fields", () => {
    expect(bancoSearch(emptyBancoState)).toEqual({
      assuntos: undefined,
      status: undefined,
      areas: undefined,
      materias: undefined,
      caderno: undefined,
    });
  });

  it("builds_a_preset_link", () => {
    expect(bancoHref({ filter: { ...emptyFilter, statuses: ["unseen", "wrong"] } })).toBe(
      "#/banco?status=unseen,wrong",
    );
  });

  it("links_to_plain_banco_without_state", () => {
    expect(bancoHref({})).toBe("#/banco");
  });
});
