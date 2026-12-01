import { render, screen } from "@solidjs/testing-library";
import { describe, expect, it } from "vitest";
import ResultPanel from "./ResultPanel";
import { summary } from "./bankFixtures";

describe("ResultPanel", () => {
  it("shows_counts_without_question_text", () => {
    render(() => <ResultPanel summary={summary} />);
    expect(screen.getByText("140 questões")).toBeInTheDocument();
    expect(screen.getByText("Direito")).toBeInTheDocument();
    expect(screen.getByText("Erradas")).toBeInTheDocument();
  });

  it("mentions_questions_held_by_open_attempts", () => {
    render(() => <ResultPanel summary={{ ...summary, inOpenAttempt: 3 }} />);
    expect(screen.getByText("3 em tentativa aberta ficam de fora.")).toBeInTheDocument();
  });

  it("offers_no_way_to_start_a_session", () => {
    render(() => <ResultPanel summary={summary} />);
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });
});
