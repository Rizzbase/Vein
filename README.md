# Vein

Browser engine proof by Rizzbase.

Build your backend. Own your database.

Vein asks a simple question. What if the browser core was written in Blood, local data stayed under user keys, and the shell stayed honest about every borrowed part?

## Proof 0.0.6, 27 December 2026

Runnable today in Rust:

```sh
cargo test
cargo run -- examples/hello.html vein-proof.svg
cargo run -- https://example.com/ vein-https.svg
cargo run -- --window examples/images-flex.html
cargo run -- --window https://example.com/
cargo run -- --proof examples/images-flex.html vein-flex.ppm
cargo run -- --proof https://www.wikipedia.org/ vein-wiki.ppm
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

Proof 0.0.4 made navigation usable in the window: link rects from
layout with hover highlight, target in the status line and click to
navigate, relative and absolute URLs resolved, only http and https
links open and blocked schemes say so plainly. The address bar takes
typing (click or Ctrl L, Enter opens, Escape cancels, bare domains
get https, search text gets a plain no search message). Back,
forward and reload work by button and keyboard, history truncates
forward entries after back then new navigation, and loading, DNS,
TLS and HTTP errors show as status or an error page without crashing.

Proof 0.0.5 adds images and flex basics. Images decode PNG, JPEG,
GIF (first frame) and WebP through the pure Rust `image` crate with
only those four features, the documented vendor decision: four hand
written decoders would be a security liability. Sources resolve
relative, absolute and data URI (raster types only, size capped),
fetch over http and https with a 4 MiB cap, cache once per unique
source per page, and paint scaled with alpha. Width and height
attributes and CSS width, height and max width keep intrinsic ratio.
Broken, blocked or oversized images paint an alt text placeholder
and never crash the page. A linked image is clickable over its whole
rect. Live proof: wikipedia.org loads 7 images, 0 failed, logo and
donate badges painted. Flex basics cover row and column direction,
wrap, gap, justify content (start, center, end, space between,
space around, space evenly), align items (start, center, end,
stretch), flex grow, shrink, basis and shorthand, order, and min
and max width clamps, integrated with block and inline layout,
resize relayout and scroll. CSS descendant and child selectors now
match against the real ancestor chain. Screenshots:
docs/screenshots/vein-0.0.5-images-flex.png,
vein-0.0.5-flex-grow-column.png and vein-0.0.5-wikipedia.png.

Proof 0.0.6 applies Paul approved red Tiimo liquid glass design to the
real native chrome: red blood identity, pastel Focus Build Read Rest
workspace pills, active tab card, one aligned glass tray for back
forward reload address and shield, aurora colour through translucent
panels, specular rims, branching vein lines and a travelling pulse.
Workspace selection changes chrome tint and label today. Separate page
sets per workspace, real tabs in the OS window and privacy controls
behind the shield remain unbuilt and are not claimed. Screenshot:
docs/screenshots/vein-0.0.6-red-tiimo-glass.png.

Blood core compiles: checked with Blood 0.0.23, `blood check` ok,
`blood test` 14 of 14, `blood lint` 0 findings. Rect math, text metrics,
CSS specificity, capability policy, DOM node shape, tag classes, block
layout, text wrap, scheme policy, history bounds, link hit, flex grow
and shrink distribution, justify and align offsets, and image fit
decisions live in `blood/src/vein.blood`, with tests mirroring the
Rust numbers. Rust tests 42 of 42.

## Honest limits

- This is not a usable browser.
- No JavaScript execution. Scripts are counted and reported, never run. SpiderMonkey bridge plan is in `docs/JAVASCRIPT_BRIDGE.md`, not integrated.
- No Servo integration yet. Servo is a bridge plan, not a claim.
- Blood owns DOM shape and layout decisions on numbers; strings, child lists and the tree walk still run in the Rust mirror. Porting those is next, slice by slice.
- OS window navigates, but there are no separate tab page sets in the OS window yet, workspace pills change tint only, shield is visual state only, no anchor scrolling, no find in page and fetch blocks the window after the loading frame paints. No extensions, sandbox, passkeys, media playback, forms, canvas, WebGL, accessibility tree or web compatibility claim. HTTP/1.1 only, no HTTP/2.
- Images: no SVG image decoding, no animated playback beyond first frame, no srcset or responsive selection, no lazy loading, nearest neighbour scaling, and image fetch blocks page load. Decoded size caps apply.
- CSS proof covers tag, class, id, descendant and child selectors, colour, background, font size, padding, margin, width, height and the flex subset above. No grid, floats, positioning, align content, align self, baseline alignment, or em, rem and calc lengths. Shrink to fit flex sizing is an estimate, not full intrinsic sizing.

## Why Blood

Blood is early, pre alpha and unaudited. That is the point of the proof and the risk. Vein grows Blood share piece by piece, with tests, while Rust holds the shell and platform boundary. Any Servo or SpiderMonkey use must pass licence, build and sandbox review first, and the README must say exactly what is borrowed.

## Direction

Local first browsing. Encrypted profile in one Rizzbase file. User keys. Agent actions behind explicit permission. No tracking by default. No fake privacy claim before audit.

MIT licence.
