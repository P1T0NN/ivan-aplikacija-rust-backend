# Coding Rules

> **AI: read `docs/UserPreferencesForProject.md` first.** You may write crate code (SQL, sqlx, axum, serde, ...).
> The user writes all plain Rust (borrows, ownership, signatures, logic). Do not write it or say what to write.

## Folder structure

- Every feature (system) goes in its own folder: `src/features/<name>/`
  - Examples: `src/features/jobs/`, `src/features/affiliates/`
- Do not put feature code anywhere else.
- Exception: `src/database/` holds the connection pool setup (`database::pool::connect()`) and the schema
  as migrations in `src/database/migrations/`. Feature queries stay in their feature folder.
  - sqlx-cli needs the path: `sqlx migrate add --source src/database/migrations <name>` (same `--source` for `run`/`revert`).
- Exception: `src/utils/` holds small general helpers that belong to no feature and are used by several, one function per file
  (`crate::utils::snake_to_camel_case::snake_to_camel_case`). A helper used by only one feature stays in that feature's `utils/` folder.
  Time zones have a folder there, `src/utils/time_zones/`, with their config (the default).

## Endpoints and logic

Endpoints (`handlers/*_endpoint.rs`) only deal with HTTP. The logic of an action lives in its function in `mutations/` or `queries/`.

- **An endpoint** reads the request (extractors: `State`, `Extension`, `AppPath`, `AppQuery`, `ValidatedJson`), runs
  `consume_ratelimit`, calls one mutation or query, and turns its result into the response. Building the response
  (for example pagination fields like `next_page`) also belongs here.
- **A mutation or query** takes the caller (`caller_id: UserId`) and the request's values, and does everything else:
  membership and permission checks (`require_organization_permission`, `check_organization_membership`), business rules
  (for example "the owner can't be removed"), and then the database change or read. It returns the feature's error enum,
  so its checks return errors like `Err(OrganizationError::MemberNotFound)` without `.into()`.
- Example: [`remove_organization_member_endpoint.rs`](../src/features/organizations/handlers/remove_organization_member_endpoint.rs)
  is rate limit, one call, return; [`remove_organization_member.rs`](../src/features/organizations/mutations/remove_organization_member.rs)
  has the checks and the DELETE.
- If another action later needs the same database change with different rules, split the query into its own function then.

## Success responses

A successful response says what happened with its HTTP status code. There are no result codes
(no `"..._SUCCESSFULLY"` strings): the frontend knows which request it sent, so the status is enough,
and any success message shown to the user lives in the frontend.

| Situation | Status | Body | Handler returns |
|---|---|---|---|
| Read (GET) | `200 OK` | the data | `AppResult<Json<T>>` |
| Create | `201 Created` | the new thing's id or data when the frontend needs it, otherwise empty | `AppResult<(StatusCode, Json<T>)>` or `AppResult<StatusCode>` |
| Action with nothing to return (update, delete, transfer, send...) | `204 No Content` | empty | `AppResult<StatusCode>` |
| Work handed to the background queue (the result comes later or is never shown) | `202 Accepted` | empty | `AppResult<StatusCode>` |
| Error | 4xx / 5xx | the `AppError` JSON (see Errors) | `Err(...)` |

- Example of a create with data: [`create_organization_role_endpoint.rs`](../src/features/organizations/handlers/create_organization_role_endpoint.rs)
  returns `Ok((StatusCode::CREATED, Json(CreateOrganizationRoleResponse { role_id })))`.
- Example of an action: [`remove_organization_member_endpoint.rs`](../src/features/organizations/handlers/remove_organization_member_endpoint.rs)
  returns `Ok(StatusCode::NO_CONTENT)`.
- A mutation with nothing to return returns `Result<(), FeatureError>`; the endpoint picks the status.

## Database naming

- Tables, columns, types, constraints and indexes are camelCase: `"ratelimitBucket"."bucketKey"`.
- Postgres lowercases unquoted names, so always double-quote them in SQL: `SELECT "bucketKey" FROM "ratelimitBucket"`.
- Structs read with `sqlx::FromRow` need `#[sqlx(rename_all = "camelCase")]`.
- Postgres enums mapped with `sqlx::Type` need the quotes inside `type_name`: `#[sqlx(type_name = "\"ratelimitScope\"")]`.
  Without them sqlx fails at runtime with `TypeNotFound`, and the compile-time check does not catch it.

## Queries

- Every query has a plain-English `//` comment above it: what it does, what it changes, what it returns.
- Only use the checked macros: `sqlx::query!`, `sqlx::query_as!`, `sqlx::query_scalar!`. They check every table, column and type against the real database at compile time.
- The unchecked functions `sqlx::query`, `sqlx::query_as`, `sqlx::query_scalar` are banned in `clippy.toml` (`cargo clippy` fails on them).
- After adding a migration, apply it before building (`sqlx migrate run --source src/database/migrations`), or queries using it won't compile.
- `mod.rs` files only declare modules (`pub mod x;`). No `pub use` re-exports, functions, types, impls or constants. Put code in a named file next to it, and import it by its full path (`crate::clock::clock_utils::clock_now`).

### Pagination queries

Use the pagination mode requested by the feature. The admin users endpoint uses offset pagination. The users cursor query is a reference for features that request cursor pagination.

**Offset.** Validate the one-based page and effective page size with `calculate_offset_pagination`. Bind the resulting limit and offset in that order. Use a stable, unique sort key and count the whole matching list to get an exact total. Use `calculate_next_offset_page` in Rust and return `next_page`, `total`, and the effective `page_size`. Return `null` for `next_page` when there is no next page. The full SQLx example is [`fetch_users.rs`](../src/features/user/queries/fetch_users.rs).

```sql
-- Reads one page of user IDs in ID order without changing any rows.
SELECT "id" FROM "user" ORDER BY "id" LIMIT $1 OFFSET $2;

-- Counts all matching users without changing any rows.
SELECT COUNT(*) FROM "user";
```

**Cursor.** Bind the previous cursor's ID as `$1` (`NULL` for the first page) and `page_size + 1` as `$2`. Compare against the same unique key used for sorting. Use `calculate_cursor_pagination` in Rust to trim the extra row and get `next_cursor` from the last returned row when another page exists. Return `null` on the last page. If a feature exposes a cursor API, Rust owns the cursor format and the frontend sends the returned cursor back unchanged. The full SQLx example is [`fetch_users_cursor.rs`](../src/features/user/queries/fetch_users_cursor.rs).

```sql
-- Reads user IDs after the cursor and returns up to one extra row without changing any rows.
SELECT "id" FROM "user"
WHERE ($1::text IS NULL OR "id" > $1)
ORDER BY "id" LIMIT $2;

-- Counts matching users up to the configured cap without changing any rows.
SELECT COUNT(*) FROM (SELECT 1 FROM "user" LIMIT $1) AS counted_users;
```

When a list has filters, use the same filters in the row and count queries. The count covers the full filtered list across pages. For the cursor example, bind `PAGINATION_CONFIG.cursor_count_limit` in the count query and treat totals at the cap as a lower bound.

## Rust control flow

- Evaluate any `if` condition that awaits, propagates an error, or uses a multiline method chain in a clearly named boolean variable first. Use that variable as the `if` condition.
- Use `if let` when only one pattern needs an action and every other outcome can fall through.
  - Use `if let Err(error) = result` to handle a failure when success can continue. If the function returns `Result<(), E>` and this is its last operation, return `Ok(())` after the error check.
  - Use `if let Ok(value) = result` to act on success when it is intentional to ignore the error.
- Use `let ... else` when one pattern gives you values you need in the rest of the block and a mismatch should exit the current path with `return` or `continue`. The bindings are available after the statement.

  ```rust
  let Some((name, value)) = pair.trim().split_once('=') else {
      continue;
  };
  ```

- Use `match` when multiple outcomes need different handling or when the expression needs to produce a value from the matched result.

## JSON naming

- Every JSON key the frontend sends or receives is camelCase: `{ "createdAt": ..., "isOwner": ... }`. Rust fields stay snake_case.
- Every struct that derives `Serialize` or `Deserialize` for a request or response gets `#[serde(rename_all = "camelCase")]`, even if all its fields are one word today, so a field added later is already covered.
  - This is separate from `#[sqlx(rename_all = "camelCase")]`, which only names database columns. A `FromRow` struct sent as JSON needs both.
  - Not for structs that talk to an outside API with its own naming (e.g. `resend`), and not for `#[serde(transparent)]` wrappers like `UserId`.
- Validation errors name fields in camelCase too. garde errors are converted in `validation_errors.rs`. Field names written by hand in `FieldError::new(...)` must already be camelCase: `FieldError::new("pageSize", ...)`.
- Enum values are a separate thing: they are strings, not keys, and match the database value (`"view_members"`).

## JSON request validation

- In `*_endpoint.rs` files, extract JSON request bodies with `ValidatedJson(payload): ValidatedJson<RequestType>`. Import `ValidatedJson` from `crate::features::validation::validation_types` and declare the request's rules with `#[derive(garde::Validate)]` and field-level `#[garde(...)]` attributes in the feature's `*_types.rs` file.
- Use a plain `Json<T>` request extractor only when the user gives a reason or the implementing agent identifies and states a concrete reason for that endpoint. JSON responses can still use `Json<T>`.

## Errors

The only error system is `src/errors.rs`. Do NOT create another error type, response format, error helper, or `IntoResponse` impl for errors. Reuse what exists.

1. Every handler returns `AppResult<T>`:
   ```rust
   async fn get_affiliate(...) -> AppResult<Json<Affiliate>> { ... }
   ```
2. Each feature has one error enum in a `<feature>_errors.rs` file in its folder (e.g. `src/features/ratelimit/rate_limit_errors.rs`), made with `thiserror`:
   ```rust
   #[derive(Debug, thiserror::Error)]
   pub enum AffiliateError {
       #[error("affiliate not found")]
       NotFound,
       #[error(transparent)]
       Db(#[from] sqlx::Error),
   }
   ```
3. Map it to `AppError` with an exhaustive `match`. Never use `_ =>` (clippy denies it):
   ```rust
   impl From<AffiliateError> for AppError {
       fn from(e: AffiliateError) -> Self {
           match e {
               AffiliateError::NotFound => AppError::NotFound("affiliate"),
               AffiliateError::Db(e) => AppError::internal(e),
           }
       }
   }
   ```
4. In handlers and services, propagate with `?`. Unexpected errors: `.map_err(AppError::internal)?`.
5. Pick the `AppError` variant by meaning:
   - `BadRequest` malformed input, `Validation` per-field form errors, `Unauthorized` not logged in,
     `Forbidden` no permission, `NotFound` missing resource, `Conflict` duplicate/state clash,
     `RateLimited` too many requests, `Internal` our bug or infra failure.
6. Need a new kind of HTTP error? Add a variant to `AppError` in `src/errors.rs`, then fix every `match` the compiler points to.

Never:
- `unwrap()` / `expect()` in request code.
- Return `StatusCode`, `String`, or custom JSON as an error from a handler.
- Put secrets or internal details in `BadRequest`/`Conflict` messages. The client sees them.

## Background work and audit logs

- Use the existing `fire_and_forget` with the shared queue in `AppState` for best-effort side effects that may be lost without affecting the core operation. The caller continues as soon as it submits the task. Use the PostgreSQL job queue for work that needs durable retries. See [Background queues system design](BackgroundQueuesSystemDesign.md).
- When a PostgreSQL job performs multiple external actions, give each action its own idempotency key in the form `<job-id>:<action-name>`. For example, use `format!("{}:welcome-email", job_id)` and `format!("{}:admin-notification", job_id)`. Pass each key to the service when it supports idempotency keys, and reuse the same key for that action on every retry.
- When adding or changing a mutation, check whether someone needs to know who changed what. Record audit events for actions such as administrative changes, permission changes, and destructive operations. Use `record_audit_event` to build the event task and submit it through `fire_and_forget` after the mutation commits.
- When every successful mutation must have a durable audit record, write the audit row in the same PostgreSQL transaction as the mutation. See [Audit logs system design](AuditLogsSystemDesign.md).

## Tests

- All tests go in `/tests/` (e.g. `tests/errors.rs`, `tests/affiliates.rs`). Never in `src/`, no `#[cfg(test)]` modules.
- Tests import from the library crate: `use rust_starting_template::...`. Anything a test needs must be `pub` and exported from `src/lib.rs`.
