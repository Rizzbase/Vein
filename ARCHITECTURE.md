# Vein architecture

## Layers

1. Blood core direction: DOM, CSS cascade, layout, local data policy, permission policy.
2. Rust shell today: CLI, file loading, process boundary, platform adapters, proof renderer.
3. Servo bridge later: candidate components for parsing, style or layout only after licence and build review. Not integrated in proof 0.0.1.
4. SpiderMonkey bridge later: JavaScript behind a trait, separate process, no ambient file or network access. Not integrated in proof 0.0.1.
5. Rizzbase profile later: encrypted history, bookmarks, credentials metadata and agent grants in one user owned file. Not in proof 0.0.1.

## Pipeline in proof 0.0.2

HTTP fetch or local file to HTML text. HTML to DOM. UA stylesheet plus style element to CSS rules. Cascade to computed style. Block and inline layout to box tree. Box tree to SVG paint, optionally inside shell chrome with tab, history, resize and scroll state. Scripts counted, never executed.

## Security rules from day one

- Web content gets no file, network, clipboard or credential access by default.
- Script, when it lands, runs out of process with explicit capability grants.
- Every borrowed engine part is named in README and licence notices.
- No privacy or security claim without a test or audit behind it.
- Profile data encrypts with user keys before any sync exists.

## Repo plan

- `src/` Rust proof engine and shell.
- `blood/` Blood core sketch, to become compiled and tested core.
- `examples/` small pages the proof can render.
- `docs/` security, roadmap and bridge decisions.
