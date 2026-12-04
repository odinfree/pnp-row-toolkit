# Stafettehölzli (handoff template for a fresh lane)

Copy, fill, keep it under about 80 lines. Written for a reader that knows nothing but this file and the status file.
Distilled from the handoffs our coordinator, builder and research lanes passed on during 1-4 Dec 2026. One CURRENT
section only; history goes to an archive file that nobody reads whole (grep it).

```markdown
# HANDOFF <role> -> next <role> session (<date, time, time zone>)

Read first: <status file> (newest first), then this file. Older handoffs: <paths> (grep, never print whole).
Time zones: <which files use UTC, which local time>.

## Takeover steps (in order, exact commands)
- Environment every shell needs: <PATH and tool lines>.
- Register your address: <file or command>. Daemons that cached the OLD address at start and must be restarted:
  <name: exact restart command; where its log goes>. Do it BEFORE the old session ends if a daemon is its child.
- Quiet window before restarts: <what must be idle, how to check>.
- Tick: <the periodic check you run, its interval, where it writes one line>.

## Who is who (<time>)
- Owner contact: <role / channel>. Lane manager: <address>. Gate machine lane: <address>. Other mains: <addresses>.
- Lanes working for you: <name: model, job, address>.

## Standing orders (who set them, when)
- <order, verbatim if short> (<owner / coordinator>, <date time>)

## Rules in force (with the reason)
- Memory: <lines>. Wall: <lines>. Templates: <default render>. First-file-of-a-kind duty: <who checks it>.

## Live units (what runs, where, how to stop it)
| Unit | What | Stop | Log |
|---|---|---|---|

## Open items (numbered; each with the next action and who does it)
1. ...

## Measured / refuted since the last handoff (pointers to evidence, not prose)
- <claim>: <file:line or receipt path>

## Do not
- <the traps the last session fell into>
```

Rules we learned for handoffs:
- Write it before you are at the limit, at about half the context window (SWAP-AT-HALF-CONTEXT.md).
- Say what is measured and what is projected; give the evidence path for every number.
- List every daemon or watcher that names your address; those are the things that break silently after a swap.
- The new session sends one "live" line; only then does the old one stop.
