import type { AnswerResult } from "../../bindings/AnswerResult";

/** Takes the explanation and references from `explained`, keeping the rest of `current`. */
export function mergeExplanation(current: AnswerResult, explained: AnswerResult): AnswerResult {
  if (current.id !== explained.id) return current;
  const { explanation, refs } = explained.reveal;
  return { ...current, reveal: { ...current.reveal, explanation, refs } };
}
