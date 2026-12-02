import { emptyFilter } from "./filterUrl";
import type { BancoState } from "./filterUrl";

/** Shortcuts to a filter, shared by Banco and Início. */
export const presets = {
  errors: { filter: { ...emptyFilter, statuses: ["wrong"] } },
} satisfies Record<string, Partial<BancoState>>;
