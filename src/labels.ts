import type { Agent } from "./bindings/Agent";
import type { Effort } from "./bindings/Effort";
import type { Outcome } from "./bindings/Outcome";
import type { Period } from "./bindings/Period";
import type { QuestionType } from "./bindings/QuestionType";
import type { Role } from "./bindings/Role";
import type { StudyStatus } from "./bindings/StudyStatus";

export const agentLabels: Record<Agent, string> = {
  claude: "Claude Code",
  codex: "Codex",
  pi: "Pi",
};

export const effortLabels: Record<Effort, string> = {
  off: "Desligado",
  minimal: "Mínimo",
  low: "Baixo",
  medium: "Médio",
  high: "Alto",
  xhigh: "Extra alto",
  max: "Máximo",
};

export const roleLabels: Record<Role, { name: string; hint: string }> = {
  generate: { name: "Gerar questões", hint: "Escreve o pacote de questões." },
  blind_check: {
    name: "Conferência às cegas",
    hint: "Responde as questões sem ver o gabarito.",
  },
  recheck: { name: "Revisão sob demanda", hint: "Reconfere um gabarito que você contestou." },
  explain: { name: "Explicação sob demanda", hint: "Escreve a explicação que faltava." },
};

export const agents: Agent[] = ["pi", "codex", "claude"];
export const roleOrder: { role: Role; key: "generate" | "blindCheck" | "recheck" | "explain" }[] = [
  { role: "generate", key: "generate" },
  { role: "blind_check", key: "blindCheck" },
  { role: "recheck", key: "recheck" },
  { role: "explain", key: "explain" },
];

export const questionTypeLabel: Record<QuestionType, string> = {
  multiple: "Múltipla escolha",
  boolean: "Certo/Errado",
};

const outcomeLabels: Record<Outcome, { singular: string; plural: string }> = {
  correct: { singular: "certa", plural: "certas" },
  wrong: { singular: "errada", plural: "erradas" },
  blank: { singular: "em branco", plural: "em branco" },
  annulled: { singular: "anulada", plural: "anuladas" },
};

export const outcomeLabel = (outcome: Outcome, count: number) =>
  count === 1 ? outcomeLabels[outcome].singular : outcomeLabels[outcome].plural;

/** What the reveal says about the user's answer; also what the live region announces. */
export const outcomeText: Record<Outcome, string> = {
  correct: "Você acertou.",
  wrong: "Você errou.",
  blank: "Questão em branco.",
  annulled: "Questão anulada: não entra na pontuação.",
};

export const studyStatusLabels: Record<StudyStatus, string> = {
  unseen: "Nunca resolvidas",
  wrong: "Erradas",
  correct: "Acertadas",
  flagged: "Sinalizadas",
};

export const periods: Period[] = ["all", "day", "week", "month", "year"];

export const periodLabels: Record<Period, string> = {
  all: "Todo o período",
  day: "1 dia",
  week: "7 dias",
  month: "1 mês",
  year: "1 ano",
};
