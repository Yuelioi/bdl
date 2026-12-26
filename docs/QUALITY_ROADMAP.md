# BDL quality roadmap

BDL is moving from an early product implementation toward a maintainable open-source desktop application. This roadmap keeps behavior changes, structural refactors, and visual changes independently reviewable.

## Quality baseline

| Area                 | Current score | Evidence                                                                                                                    | Target |
| -------------------- | ------------: | --------------------------------------------------------------------------------------------------------------------------- | -----: |
| Accessibility        |         3 / 4 | Shared controls expose labels and focus states; end-to-end keyboard and automated accessibility coverage are still missing. |  4 / 4 |
| Performance          |         3 / 4 | Parsing is paged and media hydration is deferred; large lists still need measured rendering thresholds.                     |  4 / 4 |
| Theming              |         3 / 4 | Tokenized light/dark themes exist; a few state treatments remain local to pages.                                            |  4 / 4 |
| Responsive stability |         2 / 4 | Desktop widths are handled, but narrow-window and text-scaling contracts are not tested.                                    |  3 / 4 |
| UI consistency       |         3 / 4 | Shared primitives and workspace patterns exist; settings and some dense toolbars still diverge.                             |  4 / 4 |

Baseline: **14 / 20 — good, with structural risks that should be addressed before feature growth.**

## P1 — automated quality gates

- [x] Keep Rust formatting, Clippy, tests, Vue type checking, style lint, and frontend tests mandatory in CI.
- [x] Run Vue and TypeScript semantic lint with zero warnings.
- [x] Add component-level semantic and keyboard tests for dialogs, menus, tabs, pagination, selection, and virtualized tree focus.
- [x] Exercise desktop and mobile workspaces with Playwright functional tests. Inspect running application screenshots for visual acceptance.

Exit condition: a pull request cannot merge with a type, semantic lint, style, unit-test, or functional regression.

## P1 — deepen backend modules

Keep the Tauri command interface stable as the backend evolves. The [architecture guide](ARCHITECTURE.md) lists the modules responsible for each operation and the queue measurements contributors can repeat.

- [x] Extract deterministic source paging, source identity parsing, page merging, and initial expansion rules into `parse_session`.
- [x] Move selection normalization and on-demand part hydration into `parse_session`.
- [x] Extract duplicate handling, startup recovery, and guarded queue transitions into `queue_coordinator`.
- [x] Move diagnostic credential, URL, header, task, and log sanitization behind a tested export module.
- [x] Extract media attachment selection, completed-resource lookup, and NFO generation from the command worker.
- [x] Separate scheduling, download execution, progress delivery, and media finalization. Exercise downloads against a local HTTP server without a window.
- [x] Keep the account snapshot, credential cache, and QR login lifecycle in `AccountSession`. Test concurrent reads during a failed account change.
- [x] Share transition rules across individual, batch, and MCP queue actions. Publish changes to memory only after SQLite commits.
- [x] Separate record removal from confirmed file deletion. Check for shared checkpoints and preserve finished files when clearing records.
- [x] Measure single-row commits, single-record removal, and batch cleanup against real SQLite files.

Each module owns its invariants and tests. Avoid adding pass-through layers.

The exit condition is that command adapters handle only validation and translation, and each state transition can be tested through one module interface.

## P2 — frontend state and page structure

- [x] Centralize settings navigation and select-option catalogs with uniqueness tests.
- [x] Move settings bindings, validation, derived descriptions, initialization, save, reset, and restore behavior into `useSettingsForm` while the settings store remains the source of truth.
- [x] Extract download and media settings sections behind the shared `SettingsForm` interface.
- [x] Split naming, processing, archive, and maintenance sections without duplicating store ownership.
- [x] Separate transfer queries, dialogs, menus, bulk actions, task details, lifecycle, and command dispatch into tested modules.
- [x] Extract stable transfer sorting, search normalization, and bulk-action eligibility into tested pure queries.
- [x] Extract scheduling and per-task speed-limit dialog state behind an injected queue interface.
- [x] Extract context-menu positioning, lifecycle actions, task action composition, and dispatch behavior.
- [x] Extract bulk-action scope, status eligibility, and queue dispatch behind a narrow queue interface.
- [x] Extract task-detail selection, progress, logs, loading state, title, and refresh behavior.
- [x] Extract exhaustive single-task command dispatch and local configuration actions behind a narrow queue interface.
- [x] Centralize transfer-page refresh and window-listener ownership; keep global queue listeners at the app boundary.
- [x] Keep parse orchestration in the parse store while moving tree, filtering, and batch-selection transformations into tested pure modules.
- [x] Use one page shell, shared toolbar primitives, shared selection action bars, and one empty/error pattern across all five pages.

Exit condition: pages compose domain modules and shared UI primitives instead of owning repeated interaction behavior or large style blocks.

## P2 — list stability and performance

- [x] Virtualize parsed content and transfer history at 200 rows with shared, tested window and overscan rules.
- [x] Preserve page-local selection, scroll position, and filters across workspace changes with cached page instances.
- [x] Lazy-load remote content images and reserve fixed cover aspect ratios to prevent layout shifts.
- [x] Coalesce presentation-only progress events to at most 5 Hz per channel in the worker while task commands remain immediate.

Exit condition: 10,000-item sources and long-running queues remain responsive and memory use is bounded.

## P2 — contributor experience

- [x] Document module ownership, invariants, and change routing for each major backend and frontend area.
- [x] Add issue and pull-request templates with reproduction, screenshots, and verification fields.
- [x] Publish a supported-platform test matrix and release checklist.
- [x] Keep generated frontend declarations out of semantic lint and version-control review noise.

## Change discipline

- One concern per commit: behavior, refactor, visual polish, or tooling.
- Add characterization tests before moving stateful code.
- Prefer a deep module over a new shallow wrapper.
- Extend existing design tokens and primitives before adding page-local CSS.
- Every user-visible state must define default, hover, focus, disabled, loading, empty, error, and dark-theme behavior where applicable.
