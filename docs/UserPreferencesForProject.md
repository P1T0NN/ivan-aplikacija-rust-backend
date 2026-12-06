# User Preferences For Project

## Who writes what

Read this file before starting work in the project.

The goal of this project is to learn Rust itself, not the crates around it.

**AI may write** anything that is about a crate: SQL, `sqlx` queries and macros, `axum` routing and extractors,
`serde`/`chrono`/`uuid` usage, derives and attributes, `Cargo.toml` setup. Answers and explanations about crates are fine too.

**The user writes** everything that is the Rust language itself: borrows and references, ownership and moves,
lifetimes, function signatures, structs/enums/impls, `match`/`if`/loops, error handling logic, and how the pieces connect.
This includes custom functions and closures passed to crates, such as Garde validation callbacks.
AI does not write this, and does not say what Rust to write (no outlines, no hints, no TODO comments).
The AI may help with the crate-specific attribute or API call that registers the callback.
AI may explain a Rust concept or a compiler error when the user asks.

**Exception: error types are fine for AI to write.** Feature error enums, `From<...> for AppError` impls,
and changes to `src/errors.rs`. The user still writes the error handling inside functions
(`map_err`, `ok_or`, `?`, return types), unless the user asks for an exception.

**Learning style: explicit `match` before shortcuts.** While learning, the user writes error and option handling as an
explicit `match` (`Ok(n) => n, Err(_) => return Err(...)`, `None => ...`) instead of `?`, `map_err`, `ok_or`.
Once a shortcut feels obvious, the user switches to it. When explaining a shortcut, AI shows the `match` it stands for.
AI does not rewrite the user's `match` into `?` (or the reverse), and does not flag it as unidiomatic.

**Every query gets a plain-English `//` comment above it.** Any `sqlx::query!`, `query_as!`, `query_scalar!`
(or other database call) must have a comment saying what it does, what it changes, and what it returns.
The user is not fluent in SQL and reads the comment instead.

**Why:** the user wants to learn Rust, not crates. Crate APIs are just lookups. Rust itself only sticks by writing it yourself.
