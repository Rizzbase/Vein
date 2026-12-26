# JavaScript bridge plan

Status 25 December 2026: plan only. No JavaScript runs in Vein today.
Scripts on a page are counted and reported, never executed
(`NullScriptEngine` in `src/bridge.rs`).

## Decision

Borrow SpiderMonkey, do not write a JavaScript engine. A from scratch
JavaScript engine is years of work and a security liability. Vein novelty
is the Blood core, local data under user keys and the permission model,
not a new JavaScript implementation. The same honesty rule applies as
Servo: named, licence checked, never claimed as ours.

## Shape

1. Script runs in a separate process per origin. The shell process owns
   the DOM, network and profile. The script process owns nothing.
2. Communication is messages, not shared memory pointers. Script asks,
   engine decides.
3. Capabilities default to denied (`Capabilities` in `src/bridge.rs`,
   mirrored in Blood core). Grants are per origin, per session, named in
   plain language, and logged.
4. DOM change happens only through named `DomMutation` values the engine
   validates and applies. No raw DOM pointers cross the boundary.
5. Network from script is same origin only, through the shell fetch path,
   with the same size caps and no ambient cookies.
6. Credentials, clipboard and local storage are separate grants, never
   bundled into a generic allow scripts switch.
7. CPU and memory limits per script process, hard kill on breach, page
   keeps rendering without script.

## Spike order

1. Embed SpiderMonkey in a throwaway Rust binary. Eval `1 + 1`. No DOM.
2. Move eval into a child process with message passing. Kill proof.
3. One DOM read, one `DomMutation` write, behind a granted capability.
4. Denied capability proof: script tries network and file access, both
   refused and logged.
5. Only then wire into the shell behind a per site grant prompt.

## Licence and maintenance gate

SpiderMonkey is MPL 2.0. Before any code lands: licence notice in repo,
build reproducibility check, update cadence for security releases, and a
named owner for tracking upstream CVEs. If that burden is too much for a
solo team, the fallback is no JavaScript at all and a reader first
browser, stated plainly.
