# FilterPanel
The filter bar across the top of Banco: status toggles, then one drop-down per group, then the active filters. Groups combine with AND between them and OR inside a group; every choice shows how many questions it holds.

- Markup: `.card.filter-panel` > `fieldset.filter-status`, `.filter-selects`, `.filter-active`.
- **Status** (`fieldset.filter-status`, legend *Status*): compact toggle buttons (`.btn` with `aria-pressed` and a `badge-count`): *Nunca resolvidas*, *Erradas*, *Sinalizadas*, in that order.
- **Drop-downs** (`.filter-selects`, a grid of `minmax(12rem, 1fr)` columns): *Área*, *Matéria*, *Tópico*, *Caderno*. Each is a `.filter-select` holding a `button.filter-select-trigger` (`aria-haspopup`, `aria-expanded`) with the group name in `.filter-select-label`, a `badge-count` of how many values are chosen, and a chevron that flips when open.
- The open menu is `.filter-menu`, floating under the trigger (`shadow-overlay`): a search `.input` (*Buscar área*), then `ul.filter-menu-list` of `label.check-item` (native checkbox, `.check-label`, `.check-count`), scrolling past 16rem.
- The groups are dependent: *Matéria* lists only matters in the chosen areas, *Tópico* only topics in the chosen matters, and a trigger whose parent has nothing chosen is `disabled` (*Tópico* until a matéria is picked).
- *Caderno* lists the user's cadernos; a past-attempt filter (from Histórico *Refazer*) shows only as a chip.
- **Active filters** (`.filter-active`): *Filtrando por:* then one FilterChip per chosen value (status, area, matter, topic, caderno, attempt), and *Limpar filtros* as a `btn-link` at the end. Filters are kept in the URL; the *Filtrar* button lives in the ResultPanel, not here.
- Counts only: the panel never shows a stem, key or explanation. Counts come from Rust; the frontend never counts.
