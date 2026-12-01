# BancoScreen
The rebuilt Banco: the one place to choose questions and start a session. Presets on top, then the FilterPanel as a bar across the page, then the ResultPanel under it, and the Pagination at the bottom, all state in the URL.

Composition: `h1` *Banco* with `.bank-presets` (default buttons with `aria-pressed` when the current filters equal the preset, each with its `badge-count`), then `.bank-layout` (one column, `content-width-wide`) > FilterPanel + ResultPanel. Inside `.bank-layout` the ResultPanel's settings sit on one line (*Ordem*, *Por página*, *Modo*) with *Filtrar* at the end, wrapping when narrow. Below the results, a centered Pagination (`nav.pagination`). Counts only: Banco never shows a stem.
