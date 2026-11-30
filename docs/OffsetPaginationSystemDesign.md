# Offset pagination system design

## Request and response

An offset-paginated list such as `list_users` returns the rows for the requested page and the total count of records matching the list query. For an unfiltered users list, the total count is the number of rows in the `user` table. If the list is filtered, the total count reflects the same filters across all pages.

The frontend requests a page number and page size. The first page is page 1. Pages use a consistent sort order so each request selects the intended slice of the list.

## Users page example

1. When the users page opens, the frontend requests page 1 with a page size of 100.
2. The response contains the first 100 users and the total count. With 10,000 users, the frontend can immediately show page 1, controls for navigating 100 pages, and the label **Total of 10,000 users**.
3. When someone selects page 2, the frontend requests page 2 and displays its rows once the response arrives. Each subsequent page is fetched when requested.

The total count lets the frontend show the full size of the list from the first response. Only the requested page's rows are fetched and sent on each request.
