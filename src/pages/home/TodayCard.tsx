import { A } from "@solidjs/router";
import { Match, Switch } from "solid-js";
import { formatPercent } from "../../format";
import { bancoPath, emptyFilter } from "../bank/filterUrl";
import type { TodayAction } from "./todayAction";

/** The highlighted card at the top of Início: one main action, chosen by urgency. */
export default function TodayCard(props: { action: TodayAction }) {
  return (
    <section class="card card-wide today-card" aria-labelledby="today-title">
      <Switch>
        <Match when={props.action.kind === "weakest" && props.action.topic} keyed>
          {(topic) => (
            <>
              <p class="today-kicker">Treine seu assunto mais fraco</p>
              <h2 id="today-title">{topic.topic}</h2>
              <p class="muted">
                {topic.area} › {topic.matter} · aproveitamento de{" "}
                {formatPercent(topic.stats.score.achievement)}
              </p>
              <A
                class="btn btn-primary"
                href={bancoPath({ filter: { ...emptyFilter, topicIds: [topic.topicId] } })}
              >
                Treinar assunto
              </A>
            </>
          )}
        </Match>
        <Match when={props.action.kind === "start"}>
          <p class="today-kicker">Comece por aqui</p>
          <h2 id="today-title">Nenhuma questão respondida ainda.</h2>
          <p class="muted">Escolha um caderno ou um assunto no Banco.</p>
          <A class="btn btn-primary" href="/banco">
            Ir para o Banco
          </A>
        </Match>
      </Switch>
    </section>
  );
}
