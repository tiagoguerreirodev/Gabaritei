import { render, screen } from "@solidjs/testing-library";
import { describe, expect, it } from "vitest";
import ResultPanel from "./ResultPanel";
import { summary } from "./bankFixtures";

describe("ResultPanel", () => {
  it("shows_counts_without_question_text", () => {
    render(() => <ResultPanel summary={summary} />);
    expect(screen.getByText("140 questões")).toBeInTheDocument();
    expect(screen.queryByText("Direito")).not.toBeInTheDocument();
  });

  it("shows_no_breakdown", () => {
    render(() => <ResultPanel summary={summary} />);
    expect(screen.queryByText(/em tentativa aberta ficam de fora/)).not.toBeInTheDocument();
    expect(screen.queryByRole("list", { name: "Por área e status" })).not.toBeInTheDocument();
  });

  it("offers_no_way_to_start_a_session", () => {
    render(() => <ResultPanel summary={summary} />);
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });
});
