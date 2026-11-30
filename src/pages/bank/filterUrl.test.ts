import { describe, expect, it } from "vitest";
import { bancoHref, bancoSearch, emptyBancoState, emptyFilter, parseBanco } from "./filterUrl";
import type { BancoState } from "./filterUrl";

describe("Banco URL state", () => {
  it("round_trips_every_field", () => {
    const state: BancoState = {
      filter: {
        topicIds: [3, 5],
        statuses: ["wrong", "due"],
        collectionId: "c-1",
        attemptId: "a-1",
      },
      areas: ["Direito", "Português, língua"],
      matters: ["Direito › Constitucional"],
      order: "random",
      mode: "exam",
      page: 3,
      perPage: 10,
      seed: 42,
    };
    expect(parseBanco(bancoSearch(state))).toEqual(state);
  });

  it("drops_unknown_values", () => {
    const parsed = parseBanco({
      status: "wrong,bogus",
      assuntos: "3,x,-1",
      ordem: "sideways",
      modo: "race",
      porpagina: "7",
      pagina: "0",
      semente: "x",
    });
    expect(parsed).toEqual({
      filter: { ...emptyFilter, topicIds: [3], statuses: ["wrong"] },
      areas: [],
      matters: [],
      order: null,
      mode: "study",
      page: 1,
      perPage: 20,
      seed: null,
    });
  });

  it("ignores_a_seed_the_backend_cannot_take", () => {
    expect(parseBanco({ semente: "4294967296" }).seed).toBeNull();
    expect(parseBanco({ semente: "4294967295" }).seed).toBe(4294967295);
  });

  it("omits_empty_fields", () => {
    expect(bancoSearch(emptyBancoState)).toEqual({
      assuntos: undefined,
      status: undefined,
      areas: undefined,
      materias: undefined,
      caderno: undefined,
      tentativa: undefined,
      ordem: undefined,
      modo: undefined,
      pagina: undefined,
      porpagina: undefined,
      semente: undefined,
    });
  });

  it("builds_a_preset_link", () => {
    expect(
      bancoHref({ filter: { ...emptyFilter, statuses: ["due", "wrong"] }, order: "dueFirst" }),
    ).toBe("#/banco?status=due,wrong&ordem=dueFirst");
  });

  it("links_to_plain_banco_without_state", () => {
    expect(bancoHref({})).toBe("#/banco");
  });
});
