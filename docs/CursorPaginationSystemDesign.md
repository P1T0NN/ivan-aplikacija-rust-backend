# Cursor pagination system design

## Request and response

The first request sends no cursor. The backend uses `PAGINATION_CONFIG.max_page_size` as the page size and returns the first page of rows in a consistent order. Each later request sends the `next_cursor` from the previous response and gets the rows that follow it in the same order.

The backend reads up to one extra row to check whether another page exists. If there is another page, the response includes a `next_cursor` based on the last row returned to the frontend. At the end of the list, `next_cursor` is `null`.

The response includes a `total` for the entire matching list, regardless of the cursor. PostgreSQL counts up to 100 matching rows. Values from 0 through 99 are exact. A value of 100 means the frontend should display **99+**.

## Infinite scrolling

The frontend displays the first batch, then requests the next batch as the user scrolls. It appends the new rows and keeps the latest `next_cursor` for the next request. It stops fetching when `next_cursor` is `null`.

## Numbered pages

1. On the first load, display page 1 and show **Next page** if the response includes a `next_cursor`.
2. When the user selects **Next page**, fetch page 2 using that cursor. Once the response arrives, display page 2 and add **2** to the page controls. Add later page numbers the same way as their rows arrive.
3. When the user selects a page they already visited, display its cached rows immediately without another request. The frontend caches both the rows and the next cursor for each fetched page.

Page numbers and cached results belong to the frontend. The backend serves both interfaces with the same cursor requests and responses.
