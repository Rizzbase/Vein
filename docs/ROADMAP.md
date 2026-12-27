# Roadmap

## Proof 0.0.1 done

HTML subset, CSS subset, block layout, SVG paint, box dump, tests.

## Proof 0.0.2 done, 25 December 2026

Blood 0.0.23 check, test 4 of 4, lint clean. HTTP fetch with proxy support,
redirects, chunked decoding, size caps. Real pages rendered: example.com,
CERN first web page. Window shell state and chrome paint: tabs, history,
resize, scroll. Inline text runs. JavaScript bridge plan written, scripts
counted never executed. Rust tests 11 of 11.

## Proof 0.0.3 done, 25 December 2026

HTTPS via rustls, Mozilla plus OS trust roots, proxy CONNECT, expired
certificate rejected live. Blood DOM shape, tag classes, block layout
and text wrap decisions ported with mirror tests, 7 of 7. OS window via
minifb: framebuffer paint, fontdue text, scroll, resize relayout,
proven under a virtual display; PPM paint for headless proof. Rust
tests 15 of 15.

## Proof 0.0.4 done, 26 December 2026

Usable navigation in the OS window: link rects from layout, hover
highlight and target status, click navigation with relative and
absolute resolution, blocked schemes plain, address bar typing with
bare domain https and no fake search, back forward reload by button
and keyboard, history truncation, loading and error states. Blood
scheme, history and link hit decisions, 10 of 10. Rust tests 26 of
26. Headless chrome proof screenshots plus virtual display window
run. Local only, not pushed.

## Proof 0.0.5 done, 26 December 2026

Images: PNG, JPEG, GIF first frame and WebP decoded through the pure
Rust image crate, relative absolute and data URI sources, 4 MiB fetch
cap, per page cache, ratio keeping attribute and CSS sizing, alt
placeholder for broken or blocked, linked image click rects. Live
wikipedia.org proof: 7 images loaded, 0 failed. Flex basics: row and
column, wrap, gap, justify content, align items, grow, shrink, basis,
shorthand, order, min and max clamps. CSS descendant and child
selectors match the real ancestor chain. Blood flex distribution,
justify, align and image fit decisions, 13 of 13. Rust tests 41 of
41. Screenshots plus virtual display window run. Local only, not
pushed.

## Proof 0.0.6 done, 27 December 2026

Red Tiimo liquid glass native chrome approved by Paul: blood red
identity, pastel workspace pills, active tab card, aligned glass tray,
aurora through translucent panels, specular rims, vein lines and pulse.
HTTPS, rendering, images, flex and navigation preserved. Rust tests
42 of 42, Blood tests 14 of 14. Workspace page sets, OS tabs and shield
controls remain unbuilt.

## Next

1. Port DOM strings and child lists to Blood; tree walk in Blood.
2. Grid basics, positioning, better text measurement, SVG images.
3. Tabs in the OS window, anchor scrolling, find in page, non blocking fetch.
5. SpiderMonkey bridge spike in separate process. One script, one DOM mutation, sandbox proof. Plan in JAVASCRIPT_BRIDGE.md.
6. Servo component review. Borrow only where licence and maintenance beat writing our own.
7. Rizzbase encrypted profile. History and bookmarks under user keys.
8. Agent permission model. Every action named, approved, logged.

## Never

No Chromium fork claim. No from scratch JavaScript claim. No privacy claim before audit. No production claim while Blood is pre alpha.
