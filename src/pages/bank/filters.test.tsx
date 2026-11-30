import { render, screen } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { mockIPC } from "@tauri-apps/api/mocks";
import { describe, expect, it, vi } from "vitest";
import ActiveFilters from "./ActiveFilters";
import CollectionMenu from "./CollectionMenu";
import StatusFilter from "./StatusFilter";
import TopicMenus from "./TopicMenus";
import { summary, tree } from "./bankFixtures";
import type { TopicScope } from "./topicScope";

describe("TopicMenus", () => {
  const renderMenus = (scope: TopicScope) => {
    const onChange = vi.fn();
    render(() => (
      <TopicMenus tree={tree} counts={summary.byTopic} scope={scope} onChange={onChange} />
    ));
    return onChange;
  };
  const none: TopicScope = { areas: [], matters: [], topicIds: [] };

  it("disables_matter_and_topic_until_their_parent_has_a_choice", () => {
    renderMenus(none);
    expect(screen.getByRole("button", { name: "Matéria" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Matéria" })).toHaveAttribute(
      "title",
      "Escolha uma área primeiro",
    );
    expect(screen.getByRole("button", { name: "Tópico" })).toHaveAttribute(
      "title",
      "Escolha uma matéria primeiro",
    );
  });

  it("opening_the_area_menu_lists_areas_with_counts", async () => {
    renderMenus(none);
    const trigger = screen.getByRole("button", { name: "Área" });
    await userEvent.click(trigger);
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("checkbox", { name: /^Direito\s*140$/ })).toBeInTheDocument();
  });

  it("lists_only_the_matters_of_the_chosen_areas", async () => {
    renderMenus({ ...none, areas: ["Direito"] });
    await userEvent.click(screen.getByRole("button", { name: "Matéria" }));
    expect(screen.getByRole("checkbox", { name: /^Constitucional\s*140$/ })).toBeInTheDocument();
  });

  it("lists_only_the_topics_of_the_chosen_matters", async () => {
    renderMenus({ areas: ["Direito"], matters: ["Direito › Constitucional"], topicIds: [] });
    await userEvent.click(screen.getByRole("button", { name: "Tópico" }));
    expect(screen.getByRole("checkbox", { name: /^Controle\s*100$/ })).toBeInTheDocument();
  });

  it("unchecking_an_area_drops_its_matters_and_topics", async () => {
    const onChange = renderMenus({
      areas: ["Direito"],
      matters: ["Direito › Constitucional"],
      topicIds: [1],
    });
    await userEvent.click(screen.getByRole("button", { name: /^Área/ }));
    await userEvent.click(screen.getByRole("checkbox", { name: /^Direito/ }));
    expect(onChange).toHaveBeenCalledWith({ areas: [], matters: [], topicIds: [] });
  });

  it("the_search_box_narrows_the_list_ignoring_accents", async () => {
    renderMenus({ areas: ["Direito"], matters: ["Direito › Constitucional"], topicIds: [] });
    await userEvent.click(screen.getByRole("button", { name: "Tópico" }));
    await userEvent.type(screen.getByRole("searchbox", { name: "Buscar tópico" }), "FUNDAMENTAIS");
    expect(screen.queryByRole("checkbox", { name: /Controle/ })).not.toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: /Direitos fundamentais/ })).toBeInTheDocument();
  });

  it("escape_closes_the_menu_and_returns_focus_to_the_trigger", async () => {
    renderMenus(none);
    const trigger = screen.getByRole("button", { name: "Área" });
    await userEvent.click(trigger);
    await userEvent.keyboard("{Escape}");
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    expect(trigger).toHaveFocus();
  });

  it("clicking_outside_closes_the_menu", async () => {
    renderMenus(none);
    await userEvent.click(screen.getByRole("button", { name: "Área" }));
    await userEvent.click(document.body);
    expect(screen.getByRole("button", { name: "Área" })).toHaveAttribute("aria-expanded", "false");
  });

  it("the_trigger_counts_the_chosen_values", () => {
    renderMenus({ ...none, areas: ["Direito"] });
    expect(screen.getByRole("button", { name: /^Área\s*1$/ })).toBeInTheDocument();
  });
});

describe("StatusFilter", () => {
  it("offers_three_toggles_with_counts_in_order", () => {
    render(() => (
      <StatusFilter counts={summary.byStatus} selected={["wrong"]} onChange={vi.fn()} />
    ));
    const buttons = screen.getAllByRole("button");
    expect(buttons.map((button) => button.textContent)).toEqual([
      "Nunca resolvidas 61",
      "Erradas 22",
      "Sinalizadas 3",
    ]);
    expect(buttons[1]).toHaveAttribute("aria-pressed", "true");
    expect(buttons[0]).toHaveAttribute("aria-pressed", "false");
  });

  it("toggling_keeps_the_hidden_statuses_in_enum_order", async () => {
    const onChange = vi.fn();
    render(() => (
      <StatusFilter counts={summary.byStatus} selected={["due", "blank"]} onChange={onChange} />
    ));
    await userEvent.click(screen.getByRole("button", { name: /^Erradas/ }));
    expect(onChange).toHaveBeenCalledWith(["wrong", "blank", "due"]);
  });
});

describe("CollectionMenu", () => {
  const collection = (id: string, title: string) => ({
    id,
    title,
    kind: "imported",
    contest: null,
    board: null,
    questions: 30,
    createdAt: "2026-11-11T00:00:00.000Z",
    lastFinishedAt: null,
    lastAchievement: null,
    activeAttemptId: null,
  });
  const backend = () =>
    mockIPC((command) => {
      if (command === "collections")
        return {
          items: [collection("c-1", "TRF5 2024"), collection("c-2", "Outro")],
          total: 2,
          page: 0,
          pageSize: 100,
          contests: [],
          boards: [],
        };
    });

  it("picking_a_caderno_reports_its_id", async () => {
    backend();
    const onChange = vi.fn();
    render(() => <CollectionMenu collectionId={null} onChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: "Caderno" }));
    await userEvent.click(await screen.findByRole("checkbox", { name: /^TRF5 2024\s*30$/ }));
    expect(onChange).toHaveBeenCalledWith("c-1");
  });

  it("unchecking_the_chosen_caderno_clears_it", async () => {
    backend();
    const onChange = vi.fn();
    render(() => <CollectionMenu collectionId="c-1" onChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: /^Caderno/ }));
    await userEvent.click(await screen.findByRole("checkbox", { name: /^TRF5 2024/ }));
    expect(onChange).toHaveBeenCalledWith(null);
  });
});

describe("ActiveFilters", () => {
  const renderChips = (props: {
    statuses?: ("blank" | "due" | "wrong")[];
    attemptId?: string | null;
  }) => {
    const handlers = {
      onScope: vi.fn(),
      onStatuses: vi.fn(),
      onCollection: vi.fn(),
      onClearAttempt: vi.fn(),
      onClear: vi.fn(),
    };
    mockIPC((command, args) => {
      if (command === "attempt")
        return { id: (args as { id: string }).id, title: "Revisões de hoje" };
    });
    render(() => (
      <ActiveFilters
        tree={tree}
        scope={{ areas: ["Direito"], matters: [], topicIds: [] }}
        statuses={props.statuses ?? []}
        collectionId={null}
        attemptId={props.attemptId ?? null}
        {...handlers}
      />
    ));
    return handlers;
  };

  it("shows_hidden_statuses_as_chips_that_remove_only_themselves", async () => {
    const { onStatuses } = renderChips({ statuses: ["blank", "due"] });
    await userEvent.click(screen.getByRole("button", { name: "Remover Em branco" }));
    expect(onStatuses).toHaveBeenCalledWith(["due"]);
  });

  it("removing_an_area_chip_reports_the_scope_without_it", async () => {
    const { onScope } = renderChips({});
    await userEvent.click(screen.getByRole("button", { name: "Remover Direito" }));
    expect(onScope).toHaveBeenCalledWith({ areas: [], matters: [], topicIds: [] });
  });

  it("shows_the_attempt_filter_only_as_a_chip", async () => {
    const { onClearAttempt } = renderChips({ attemptId: "a-1" });
    expect(await screen.findByText("Questões de: Revisões de hoje")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Remover tentativa" }));
    expect(onClearAttempt).toHaveBeenCalled();
  });

  it("clear_filters_is_the_last_control", async () => {
    const { onClear } = renderChips({});
    await userEvent.click(screen.getByRole("button", { name: "Limpar filtros" }));
    expect(onClear).toHaveBeenCalled();
  });
});
