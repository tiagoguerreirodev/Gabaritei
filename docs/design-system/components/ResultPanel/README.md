# ResultPanel
Banco's result, under the filter bar: what the filters match, counts only, then the session settings and *Filtrar*. It replaces the old start-session dialog.

- `.card.result-panel` > `.result-count` (*140 questões*, `display`). No note about remaining questions or pages. No per-area or per-status breakdown: the total is the only figure, followed directly by the settings.
- `.result-settings` holds *Ordem* (select of the orders the backend allows: *Não vistas primeiro*, *Aleatória*, *Revisões primeiro*, *Mais recentes primeiro*), *Por página* (select: 5, 10, 20; default 20) and *Modo* (`fieldset.radio-row`: Estudo / Simulado).
- There is no *Quantas* field: *Filtrar* loads every matching question, paginated by *Por página*, with page navigation at the bottom of the screen.
- `.result-actions` ends with the one primary button, *Filtrar*. When the only filter is a caderno, a *Todas as questões do caderno* choice appears and the button reads *Continuar* if that caderno has an open attempt.
- Nothing available: disable the button and say why in a `.result-note` (*Todas estas questões estão em uma tentativa aberta.*). Start errors go inline, not in a toast.
- Never show stems, keys or explanations here (no spoilers).
