# Vein

Browser engine proof by Rizzbase.

Build your backend. Own your database.

Vein asks a simple question. What if the browser core was written in Blood, local data stayed under user keys, and the shell stayed honest about every borrowed part?

## Proof 0.0.4, 26 December 2026

Runnable today in Rust:

```sh
cargo test
cargo run -- examples/hello.html vein-proof.svg
cargo run -- https://example.com/ vein-https.svg
cargo run -- --window examples/nav.html
cargo run -- --window https://example.com/
cargo run -- --proof examples/nav.html vein-nav.ppm
cargo run -- examples/hello.html vein-window.ppm
cd blood && blood check && blood test && blood lint
```

It parses a small HTML subset, applies a small CSS subset with a UA
stylesheet, lays out block boxes with inline text runs, wraps text, prints
the box tree and paints an SVG. It fetches real pages over HTTP and HTTPS
(rustls, Mozilla plus OS trust roots, expired certificates rejected,
proxy CONNECT for HTTPS), renders example.com over HTTPS, and opens a
real OS window (minifb framebuffer, fontdue text, scroll, resize
relayout). The same framebuffer paints to PPM for headless proof.

Proof 0.0.4 makes navigation usable in the window: link rects from
layout with hover highlight, target in the status line and click to
navigate, relative and absolute URLs resolved, only http and https
links open and blocked schemes say so plainly. The address bar takes
typing (click or Ctrl L, Enter opens, Escape cancels, bare domains
get https, search text gets a plain no search message). Back,
forward and reload work by button and keyboard, history truncates
forward entries after back then new navigation, and loading, DNS,
TLS and HTTP errors show as status or an error page without crashing.
Screenshots: docs/screenshots/vein-0.0.4-navigation.png,
vein-0.0.4-example.png and vein-0.0.4-error.png.

Blood core compiles: checked with Blood 0.0.23, `blood check` ok,
`blood test` 10 of 10, `blood lint` 0 findings. Rect math, text metrics,
CSS specificity, capability policy, DOM node shape, tag classes, block
layout, text wrap, scheme policy, history bounds and link hit decisions
live in `blood/src/vein.blood`, with tests mirroring the Rust numbers.
Rust tests 26 of 26.

## Honest limits

- This is not a usable browser.
- No JavaScript execution. Scripts are counted and reported, never run. SpiderMonkey bridge plan is in `docs/JAVASCRIPT_BRIDGE.md`, not integrated.
- No Servo integration yet. Servo is a bridge plan, not a claim.
- Blood owns DOM shape and layout decisions on numbers; strings, child lists and the tree walk still run in the Rust mirror. Porting those is next, slice by slice.
- OS window navigates, but there are no tabs in the OS window yet, no anchor scrolling, no find in page and fetch blocks the window after the loading frame paints. No extensions, sandbox, passkeys, media, images, forms, canvas, WebGL, accessibility tree or web compatibility claim. HTTP/1.1 only, no HTTP/2.
- CSS proof covers tag, class and id selectors, colour, background, font size, padding, margin, width and height. Layout is block plus inline text runs. No flex, grid, floats or positioning.

## Why Blood

Blood is early, pre alpha and unaudited. That is the point of the proof and the risk. Vein grows Blood share piece by piece, with tests, while Rust holds the shell and platform boundary. Any Servo or SpiderMonkey use must pass licence, build and sandbox review first, and the README must say exactly what is borrowed.

## Direction

Local first browsing. Encrypted profile in one Rizzbase file. User keys. Agent actions behind explicit permission. No tracking by default. No fake privacy claim before audit.

MIT licence.
