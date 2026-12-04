# Halbziit-Wächsel (swap an agent lane for a fresh session at half its context window)

Rule set by the owner on 3 Dec 2026 and kept for every long-running lane since: when a lane (coordinator, builder,
heavy lane; any vendor) reaches about half its context window, it writes its handoff, a fresh session takes over from
that handoff, and the old one stands down.

## Why: cost = calls x context

Each model call resends the whole context. Output is under 1 percent of the tokens. So the token cost of a lane is
roughly (number of model calls) x (context size), and a lane that keeps running with a big context pays for that
context on every single call, mostly to re-read things it no longer needs.

Measured on 3 Dec 2026: a coordinator at about 330k tokens of context burned 231M tokens in 6 hours. A fresh session
re-reads only the status file and the handoff, then works at a fraction of that per call. The coordinator lane was
replaced seven times in about 27 hours that day and night without losing state.

A second effect is quality: a fresh lane works from written state, not from stale assumptions buried deep in its
context. Writing the handoff also forces the old lane to say what is measured and what is not.

## How

1. The lane keeps a short state file all the time (`STATE.md`, <= 120 lines; see BRIEF-TEMPLATE.md).
2. At about half the window (measure it: `agents/ctxcheck.py`, Rucksackwaag (context meter)), it writes the handoff
   (`HANDOFF-TEMPLATE.md`, Stafettehölzli (handoff template for a fresh lane)) and asks for its replacement.
3. Launch the replacement with the standing orders restated in its launch prompt: "read STATUS and HANDOFF, take over,
   send one 'live' line". The old session keeps working until the new one says live, then stops.
4. Tell the other lanes the new address; repoint every script or watcher that names the old one (daemons that cached
   the old address at start need a restart; list them in the handoff).

## Cut calls too

- Watcher alerts go to a log that the lane reads at its tick, not into its conversation.
- Batch shell commands; put scripts in files; read verdict lines, not logs.
- One blocking wait instead of polling loops; `burncheck.py`, Brennholz-Buechhalter (token-burn meter), shows lanes
  whose calls are mostly sleeps.
- Hand digging work to short-lived sub-agents and keep only their conclusions.
