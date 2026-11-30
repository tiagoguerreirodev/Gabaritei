import type { FeedbackMode } from "../../bindings/FeedbackMode";
import type { QuestionFilter } from "../../bindings/QuestionFilter";
import type { PageSize } from "../../bindings/PageSize";
import type { SessionOrder } from "../../bindings/SessionOrder";
import type { StudyStatus } from "../../bindings/StudyStatus";

/** Everything Banco keeps in the URL. */
export interface BancoState {
  filter: QuestionFilter;
  /** Areas and matters chosen in the menus; they narrow the lists below them and the topics. */
  areas: string[];
  matters: string[];
  /** `null` means the backend's default: the first allowed order. */
  order: SessionOrder | null;
  mode: FeedbackMode;
  /** Starts at 1. */
  page: number;
  perPage: PageSize;
  /** Fixes the random choices of the order so pages don't overlap; `null` until a page is chosen. */
  seed: number | null;
}

export type BancoParams = Record<string, string | undefined>;

export const emptyFilter: QuestionFilter = {
  topicIds: [],
  statuses: [],
  collectionId: null,
  attemptId: null,
};

export const pageSizes: PageSize[] = [5, 10, 20];
export const defaultPageSize: PageSize = 20;

export const emptyBancoState: BancoState = {
  filter: emptyFilter,
  areas: [],
  matters: [],
  order: null,
  mode: "study",
  page: 1,
  perPage: defaultPageSize,
  seed: null,
};

export const studyStatuses: StudyStatus[] = ["unseen", "wrong", "blank", "due", "flagged"];
export const sessionOrders: SessionOrder[] = [
  "unseenFirst",
  "random",
  "dueFirst",
  "recentErrorsFirst",
];
/** Area and matter names may hold commas, so their lists use a character names never hold. */
const NAME_SEPARATOR = "|";
const feedbackModes: FeedbackMode[] = ["study", "exam"];

/** Reads Banco's state from the URL query. Unknown or stale values are dropped. */
export function parseBanco(params: BancoParams): BancoState {
  return {
    filter: {
      topicIds: splitList(params.assuntos).flatMap(parseTopicId),
      statuses: splitList(params.status).filter((value) => isOneOf(studyStatuses, value)),
      collectionId: params.caderno || null,
      attemptId: params.tentativa || null,
    },
    areas: splitList(params.areas, NAME_SEPARATOR),
    matters: splitList(params.materias, NAME_SEPARATOR),
    order: params.ordem && isOneOf(sessionOrders, params.ordem) ? params.ordem : null,
    mode: params.modo && isOneOf(feedbackModes, params.modo) ? params.modo : "study",
    page: positiveInteger(params.pagina) ?? 1,
    perPage: pageSizes.find((size) => String(size) === params.porpagina) ?? defaultPageSize,
    seed: positiveInteger(params.semente, MAX_SEED) ?? null,
  };
}

/** The backend's seed is a `u32`. */
const MAX_SEED = 2 ** 32 - 1;

/** A new seed for the order of Aleatória, kept in the URL so every page uses the same one. */
export function newSeed(): number {
  return 1 + Math.floor(Math.random() * MAX_SEED);
}

/** The URL query for a state; empty parts are `undefined` so the router leaves them out. */
export function bancoSearch(state: BancoState): BancoParams {
  const { filter } = state;
  return {
    assuntos: joinList(filter.topicIds),
    status: joinList(filter.statuses),
    areas: joinList(state.areas, NAME_SEPARATOR),
    materias: joinList(state.matters, NAME_SEPARATOR),
    caderno: filter.collectionId ?? undefined,
    tentativa: filter.attemptId ?? undefined,
    ordem: state.order ?? undefined,
    modo: state.mode === "study" ? undefined : state.mode,
    pagina: state.page === 1 ? undefined : String(state.page),
    porpagina: state.perPage === defaultPageSize ? undefined : String(state.perPage),
    semente: state.seed === null ? undefined : String(state.seed),
  };
}

/** A link to Banco with the given parts filled in, for presets and shortcuts. */
export function bancoHref(state: Partial<BancoState>): string {
  return `#${bancoPath(state)}`;
}

/** Like `bancoHref`, without the leading `#`, for the router's own links and redirects. */
export function bancoPath(state: Partial<BancoState>): string {
  const params = bancoSearch({ ...emptyBancoState, ...state });
  const query = Object.entries(params)
    .filter((entry): entry is [string, string] => entry[1] !== undefined)
    .map(
      ([key, value]) =>
        `${key}=${encodeURIComponent(value).replace(/%2C/g, ",").replace(/%7C/g, "|")}`,
    )
    .join("&");
  return query ? `/banco?${query}` : "/banco";
}

function splitList(value: string | undefined, separator = ","): string[] {
  return value ? value.split(separator).filter((part) => part !== "") : [];
}

function joinList(values: (string | number)[], separator = ","): string | undefined {
  return values.length > 0 ? values.join(separator) : undefined;
}

function positiveInteger(text: string | undefined, max = Number.MAX_SAFE_INTEGER) {
  const value = Number(text);
  return text && Number.isSafeInteger(value) && value > 0 && value <= max ? value : undefined;
}

function parseTopicId(text: string): number[] {
  const id = Number(text);
  return Number.isInteger(id) && id > 0 ? [id] : [];
}

function isOneOf<T extends string>(allowed: readonly T[], value: string): value is T {
  return (allowed as readonly string[]).includes(value);
}
