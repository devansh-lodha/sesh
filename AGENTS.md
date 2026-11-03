# Communication and Style

- Write in a direct, concise, information-dense, and technical manner.
- Keep language simple, clear, minimal, and easy to understand with logical progression and zero redundancy.
- Do not use emojis, em-dashes, fluff, filler, or marketing language.
- Avoid fancy bullet formatting, especially bold prefixes or titles at the beginning of bullet points. Use plain, simple bullets.
- Use inclusive, modern terminology at all times.
- Focus on understanding and applying underlying core concepts rather than surface jargon.
- Aim for the shortest possible output that completely satisfies all requirements.

# Repository Management

- Keep this file lean. Only add new guidelines or project instructions with explicit user permission.
- Consult sesh_spec.md for product requirements and plan.md for codebase architecture and module layout.
- Keep .gitignore minimal. Only add entries when required and do not bloat it.
- Use conventional commits for all git commit messages.
- Commit Cargo.lock to ensure reproducible dependency resolution across environments.
- Use a project-local temp/ directory as an ephemeral scratchpad and delete it after task completion. Never use system /tmp/.
- Keep all build outputs, test artifacts, and generated assets inside the project directory (target/, temp/, or logs/). Never write to or pollute the user's home directory.
- Load secrets, API keys, and environment configuration strictly from environment variables or untracked local configuration files without reading or modifying global user configuration files.

# Code Organization and Imports

- Name source files and leaf modules after their primary user-defined item. Use foo.rs rather than foo/mod.rs.
- Restrict non-leaf modules (such as lib.rs or top-level module routers) to module declarations and re-exports, keeping implementation logic in leaf modules.
- Do not use glob imports (use module::*), except for use super::* in inline test modules or scoped enum variant imports inside a function primarily matching on that enum.
- Import items from a single module per use statement without nested module paths inside braces (use a::b::{Bar, Baz} instead of use a::{Foo, b::Bar}).
- Import types and traits at module or function scope and reference them unqualified.
- Import top-level functions via their parent module and call them qualified with the module name (module::function()).
- Scope trait imports locally inside function bodies unless the trait is used pervasively across the file.

# API Design and Types

- Favor simplicity and directness over premature abstraction in application code.
- Prefer unique ownership and borrowing over Rc and Arc. Use reference-counted pointers only when lifetime management would otherwise be unreasonably complex.
- Prefer borrowing over .clone() unless a deep copy is required. Pass small Copy types (up to 24 bytes) by value, use Cow<'_, T> when ownership is conditional, and call Rc::clone(&ptr) or Arc::clone(&ptr) explicitly when cloning reference-counted pointers.
- Accept flexible borrowed reference types in function parameters: &T instead of &Box<T>, &[T] instead of &Vec<T>, &str instead of &String, and Option<&T> instead of &Option<T>.
- Encode domain invariants in the type system (parse, do not validate) using newtypes, enums, and the typestate pattern rather than runtime boolean flags.
- Prefer descriptive enums over bool parameters when the meaning of the boolean argument is not obvious at the call site.
- Prefer structs with named fields over tuples and multi-field tuple structs, and box oversized enum variants to keep variant sizes balanced.
- Use #[derive(...)] whenever possible. Implement Copy where valid, Default on option structs and types with new(), and standard library traits (From, TryFrom, FromStr, AsRef) instead of custom methods.
- Pair primary From implementations with explicit constructor methods (new() or from_foo()), and implement is_empty() whenever len() is implemented.
- Prefer generics (T: Trait or impl Trait) over dyn Trait unless binary size or heterogeneous collections require dynamic dispatch.
- Define traits only for generic constraints, dynamic dispatch, or extension traits (suffixed with Ext). Do not define traits merely to organize methods.
- Prefer regular functions, types, and traits over macros. If a macro is necessary, prefer declarative macro_rules! over procedural macros.
- Follow standard Rust naming conventions without obscure abbreviations or dropped letters: new(), new_with_foo(), and try_new() for constructors; as_(), to_(), and into_() for conversions; and foo(), foo_mut(), set_foo(), take_foo(), replace_foo(), with_foo(), and with_mut_foo() for accessors.
- Apply #[must_use] to pure functions, fallible status functions, and types whose return values must not be ignored.
- Apply #[non_exhaustive] to public enums and public-field structs exposed across module boundaries when variants or fields may be added later.
- Do not access external items marked #[doc(hidden)] and do not execute code before main().

# Implementation, Error Handling, and Safety

- Forbid unsafe code and unstable compiler features across the codebase.
- Use Option<T> when a missing value has a single obvious cause and Result<T, E> for recoverable failures requiring error context.
- Define typed error enums with thiserror for library and domain boundaries, chaining underlying causes with #[source]. Format error Display messages in lowercase without trailing punctuation.
- Never use unwrap(), expect(), panic!(), todo!(), unimplemented!(), or unreachable!() in application or library code.
- Never call std::panic::catch_unwind. Release builds are configured with panic = "abort".
- Prefer pattern matching (if let, let ... else, match) and the ? operator over check-then-unwrap or direct indexing.
- List all known variants explicitly when matching on #[non_exhaustive] enums, combining ignored variants with the wildcard arm (Variant | _ => {}).
- Add explicit type annotations on variable declarations (let x: Type = ...) rather than turbofish syntax when calling generic return methods (.into(), .parse()) or binding complex iterator chains.
- Prefer clear for loops over complex or stateful iterator combinator chains, intermediate .collect() calls, and Iterator::for_each. Assign multi-step iterator chains to a named variable before iterating in a for loop.
- Use format! or write! instead of the + operator when concatenating more than two strings or performing string interpolation.
- Use structured logging via tracing with key-value fields rather than interpolated format strings. Initialize subscribers only in main.rs, log errors once at the handling boundary, and never log secrets, tokens, cookies, or PII. Do not use println!(), eprintln!(), or dbg!().

# Async, Web, and Data Layer

- Never block async runtime threads with synchronous I/O or CPU-intensive work; use async APIs or offload to tokio::task::spawn_blocking.
- Never hold Mutex or RwLock guards across .await points; drop guards in an inner scope before awaiting.
- Always use bounded channels (tokio::sync::mpsc::channel) for backpressure and tokio::task::JoinSet for dynamic task lifecycles.
- Instrument spawned tasks with .instrument(span) and implement graceful shutdown via OS signal handlers and cancellation tokens.
- Keep Axum AppState cheap to clone by wrapping shared resources in Arc, use Axum 0.8+ {param} path syntax, place body-consuming extractors (Json, Bytes, String) last in handler parameter lists, and map domain errors into HTTP responses via a single IntoResponse implementation without leaking internal details.
- Use parameterized queries (sqlx::query! or sqlx::query_as!) with explicit transaction boundaries (pool.begin(), tx.commit()). Never interpolate strings into SQL or hold database transactions open across external network calls.
- When compiling to WebAssembly, keep the Rust/JS boundary coarse-grained by passing slices or buffers rather than invoking boundary crossings inside loops.

# Documentation and Testing

- Document all modules with //! and all public items with /// using Markdown syntax. Comments must explain rationale, invariants, and non-obvious behavior rather than repeating the item name. Use // for internal implementation comments.
- Include a descriptive context message in every assert!, assert_eq!, and assert_ne! invocation explaining why the condition must hold.
- Name tests descriptively (<unit>_<condition>_<expected_outcome>), structure test bodies as Arrange-Act-Assert, and use RAII (Drop) fixtures for deterministic teardown.
- Maintain unit tests inside #[cfg(test)] mod tests blocks, integration tests in tests/ (testing HTTP routers in-memory via tower::ServiceExt::oneshot), and runnable doctests on public APIs.

# Performance and Portability

- Write platform-agnostic core logic compatible across desktop (macOS, Linux, Windows), web (WASM), and mobile (iOS, Android) targets.
- Isolate target-specific and platform-specific APIs behind clean module boundaries and feature flags.
- Minimize heap allocations, redundant cloning, and main-thread blocking to maintain low latency and smooth rendering.

# UI and Design Craft

- Design in Operate mode aligned with Apple Human Interface Guidelines: prioritize scanability, earned familiarity, calm surfaces, and immediate task completion over decorative noise.
- Use a single system sans-serif font stack (-apple-system, BlinkMacSystemFont, SF Pro) with a fixed rem typographic scale (16px minimum body and input font size to prevent iOS Safari forced zoom), balanced headings (text-wrap: balance), and tabular numerals (font-variant-numeric: tabular-nums) for all timers, counts, and codes.
- Build semantic surface hierarchy using subtle tonal layers (canvas, elevated surface, recessed control track, hairline separator) in both light and dark modes. Declare elevation once and never nest cards inside cards.
- Never use thick colored left or right borders (>1px) on cards or callouts, eyebrow/kicker labels above headings, arbitrary section numbering (01/02/03), gradient text, or hard offset block shadows.
- Enforce a 44x44px minimum touch target on all interactive controls with comfortable spacing between adjacent targets.
- Never rely on color alone to communicate status or capacity; pair semantic colors with distinct shapes, borders, or text labels.
- Ensure every user flow recovers gracefully inline or redirects naturally without dead-end permission or conflict screens.

# Environment and Tooling

- Always use cargo for all build, execution, test, linting, documentation, and dependency workflows.
- Always use the latest stable Rust toolchain (edition 2024) and the latest versions of all crates and tools. Downgrade only when strictly required for compatibility.
- Maintain minimal dependencies and enable only required crate features.
- Do not add crates or install cargo or system tools without explicit prior user approval.
- Enforce all compiler, Clippy, Rustdoc, and formatting configurations in Cargo.toml, clippy.toml, rustfmt.toml, and .cargo/config.toml.
- Never suppress lints with #[allow(...)]. Use #[expect(..., reason = "...")] only when strictly necessary and justified.
- Verify all changes with cargo fmt --check, cargo check --all-targets --all-features, cargo clippy --all-targets --all-features, cargo test, and cargo doc --no-deps.
