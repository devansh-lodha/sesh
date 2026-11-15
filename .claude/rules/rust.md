---
paths:
  - "src/**/*.rs"
  - "tests/**/*.rs"
  - "Cargo.toml"
  - "clippy.toml"
  - "rustfmt.toml"
  - ".cargo/**"
---

# Rust standards

## Toolchain and lints

- Use the latest stable Rust toolchain (edition 2024) and the latest versions of every crate and tool. Downgrade only when compatibility strictly requires it.
- Keep every compiler, Clippy, Rustdoc, and formatting setting in `Cargo.toml`, `clippy.toml`, `rustfmt.toml`, and `.cargo/config.toml`.
- Never suppress a lint with `#[allow(...)]`. Use `#[expect(..., reason = "...")]` only when strictly necessary and justified.
- Forbid unsafe code and unstable compiler features.

## Code organization and imports

- Name source files and leaf modules after their primary user-defined item. Use `foo.rs`, never `foo/mod.rs`.
- Non-leaf modules (`lib.rs`, `domain.rs`, `http.rs`, `views.rs`) hold only module declarations and re-exports. Implementation lives in leaf modules.
- No glob imports, except `use super::*` in inline test modules and scoped enum-variant imports inside a function that mainly matches on that enum.
- One module per `use` statement, with no nested module paths inside braces: `use a::b::{Bar, Baz};`, never `use a::{Foo, b::Bar};`.
- Import types and traits at module or function scope and refer to them unqualified.
- Import top-level functions through their parent module and call them qualified: `module::function()`.
- Import a trait inside the function body that uses it, unless the whole file uses it.

## API design and types

- Favour simplicity and directness over premature abstraction.
- Prefer unique ownership and borrowing over `Rc` and `Arc`. Use reference counting only when lifetimes would otherwise be unreasonably complex.
- Prefer borrowing over `.clone()` unless a deep copy is required. Pass small `Copy` types (up to 24 bytes) by value, use `Cow<'_, T>` when ownership is conditional, and clone shared pointers explicitly with `Rc::clone(&ptr)` or `Arc::clone(&ptr)`.
- Accept flexible borrowed parameters: `&T` not `&Box<T>`, `&[T]` not `&Vec<T>`, `&str` not `&String`, `Option<&T>` not `&Option<T>`.
- Encode domain invariants in types (parse, do not validate) with newtypes, enums, and the typestate pattern rather than runtime boolean flags.
- Prefer a descriptive enum over a `bool` parameter whose meaning is unclear at the call site.
- Prefer structs with named fields over tuples and multi-field tuple structs. Box oversized enum variants to keep variant sizes balanced.
- Derive whenever possible. Implement `Copy` where valid, `Default` on option structs and types with `new()`, and standard traits (`From`, `TryFrom`, `FromStr`, `AsRef`) instead of custom methods.
- Pair a primary `From` implementation with an explicit constructor (`new()` or `from_foo()`), and implement `is_empty()` wherever `len()` exists.
- Prefer generics (`T: Trait` or `impl Trait`) over `dyn Trait` unless binary size or a heterogeneous collection needs dynamic dispatch.
- Define traits only for generic constraints, dynamic dispatch, or extension traits (suffixed `Ext`), never just to group methods.
- Prefer functions, types, and traits over macros. When a macro is needed, prefer `macro_rules!` over procedural macros.
- Follow standard naming without obscure abbreviations: `new()`, `new_with_foo()`, `try_new()` for constructors; `as_`, `to_`, `into_` for conversions; `foo()`, `foo_mut()`, `set_foo()`, `take_foo()`, `replace_foo()`, `with_foo()`, `with_mut_foo()` for accessors.
- Mark pure functions, fallible status functions, and types whose values must be used with `#[must_use]`.
- Mark public enums and public-field structs that cross module boundaries `#[non_exhaustive]` when variants or fields may be added.
- Never use external items marked `#[doc(hidden)]`, and never run code before `main()`.

## Errors and safety

- Use `Option<T>` when a missing value has one obvious cause, and `Result<T, E>` for recoverable failures that need context.
- Define typed error enums with `thiserror` at library and domain boundaries, chaining causes with `#[source]`. Error messages are lowercase with no trailing punctuation.
- Never use `unwrap()`, `expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or `unreachable!()` in application or library code.
- Never call `std::panic::catch_unwind`. Release builds use `panic = "abort"`.
- Prefer pattern matching (`if let`, `let ... else`, `match`) and `?` over check-then-unwrap or direct indexing.
- When matching a `#[non_exhaustive]` enum, list every known variant and fold the ignored ones into the wildcard arm (`Variant | _ => {}`).
- Annotate variable types (`let x: Type = ...`) instead of using turbofish on generic-return methods such as `.into()` and `.parse()`, and when binding complex iterator chains.
- Prefer clear `for` loops over long or stateful combinator chains, intermediate `.collect()` calls, and `Iterator::for_each`. Bind a multi-step chain to a named variable before looping over it.
- Use `format!` or `write!` instead of `+` when joining more than two strings or interpolating.
- Log through `tracing` with key-value fields, never interpolated strings. Initialize subscribers only in `main.rs`, log an error once where it is handled, and never log secrets, tokens, cookies, or personal data. No `println!()`, `eprintln!()`, or `dbg!()`.

## Async, web, and data

- Never block async runtime threads with synchronous I/O or heavy computation. Use async APIs or `tokio::task::spawn_blocking` (outgoing HTTP through `ureq` always runs on the blocking pool).
- Never hold a `Mutex` or `RwLock` guard across an `.await`; drop it in an inner scope first.
- Use bounded channels (`tokio::sync::mpsc::channel`) for backpressure and `tokio::task::JoinSet` for dynamic task lifecycles.
- Instrument spawned tasks with `.instrument(span)`, and shut down gracefully through OS signal handlers and cancellation.
- Keep the axum `AppState` cheap to clone by wrapping shared resources in `Arc`. Use axum 0.8 `{param}` path syntax, put body-consuming extractors (`Json`, `Bytes`, `String`, `Form`) last, and map domain errors to HTTP responses through one `IntoResponse` implementation that leaks no internal detail.
- If a database is ever added: parameterized queries (`sqlx::query!` or `sqlx::query_as!`) with explicit transactions (`pool.begin()`, `tx.commit()`). Never interpolate strings into SQL or hold a transaction open across an external network call.
- If any code is compiled to WebAssembly, keep the Rust and JavaScript boundary coarse: pass slices or buffers instead of crossing the boundary inside loops.

## Documentation and tests

- Document every module with `//!` and every public item with `///`, in Markdown. Comments explain rationale, invariants, and non-obvious behaviour, not the item's name. Use `//` for internal notes.
- Give every `assert!`, `assert_eq!`, and `assert_ne!` a message explaining why the condition must hold.
- Name tests `<unit>_<condition>_<expected_outcome>`, structure them as Arrange, Act, Assert, and use `Drop` fixtures for deterministic teardown.
- Keep unit tests in `#[cfg(test)] mod tests` blocks, integration tests in `tests/` (HTTP routers tested in memory through `tower::ServiceExt::oneshot`), and runnable doctests on public APIs.
- Inject time as a `Timestamp` instead of sleeping, and keep test scratch files under `target/`.

## Performance and portability

- Keep core logic platform-agnostic across desktop (macOS, Linux, Windows), web, and mobile targets.
- Put target-specific and platform-specific APIs behind clean module boundaries and feature flags.
- Minimize heap allocations, redundant cloning, and main-thread blocking to keep latency low and rendering smooth.
