# Pagination
Page navigation at the bottom of a result list: *Anterior*, the page numbers, *Próximo*, centered.

- Markup: `nav.pagination` (`aria-label="Paginação"`) > `ul.pagination-list` > `li` per item.
- Each page is a `button.pagination-link`; the current one carries `aria-current="page"` and reads as a bordered `surface` tile. Others are plain text until hover.
- *Anterior* and *Próximo* are `.pagination-link.pagination-step` with a chevron (`m15 18-6-6 6-6` / `m9 18 6-6-6-6`). On the first page *Anterior* is `disabled` (muted); on the last, *Próximo*.
- Show at most five consecutive numbers around the current page, then `.pagination-ellipsis` (*…*, `aria-hidden`) when more pages follow. Mirror it on the left when the current page is far from 1.
- Page size comes from the ResultPanel's *Por página* (5, 10, 20); changing it returns to page 1. The current page lives in the URL with the filters.
- Hidden when everything fits on one page.
