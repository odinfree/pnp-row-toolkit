# agents/ : the lane harness

The campaign ran as a fleet of language-model agent sessions ("lanes"), each with one job and a role name: a
coordinator that leases and sends, a builder lane that owns the gate machine, a lane manager that routes rows and
blockers, heavy lanes that turn rows into files, and research lanes for the hard questions. One human owner set goals
and limits and made the big calls (HISTORY.md). What made that work, in files:

| File | What |
|---|---|
| `HEAVY-LANE-RULES.md` | the rules heavy lanes worked under, each with its reason |
| `HANDOFF-TEMPLATE.md` | Stafettehölzli (handoff template for a fresh lane) |
| `BRIEF-TEMPLATE.md` | brief and STATE.md skeleton for a new research or heavy lane |
| `SWAP-AT-HALF-CONTEXT.md` | Halbziit-Wächsel (swap a lane for a fresh session at half its context window), with the cost reasoning |
| `ctxcheck.py` | Rucksackwaag (context meter): current context of every recent Claude Code and Codex session, from the session files |
| `burncheck.py` | Brennholz-Buechhalter (token-burn meter): tokens per session over the last 6 h and what the calls were spent on |

Both meters only read local session files (`~/.claude/projects/*/*.jsonl`, `~/<codex home>/sessions/...`); set
`CODEX_HOMES` if you use more than `~/.codex`. Generalised copies (paths and windows are parameters), logic unchanged.

## Habits that paid off

- **State in files, not in heads.** Every lane keeps STATE.md; every handoff says what is measured and where the
  evidence is. A lane can die at any time; its successor starts from the files.
- **Mission command.** Lanes act inside written limits without asking, fix an outage themselves at the first missed
  reply (switch role, model or lane), and report afterwards. A builder lane once sat dead for about an hour before
  anyone noticed, and an ordered change sat in four review rounds for about three hours: both were the reason for
  this rule.
- **Adversarial second opinions.** Before a route is declared dead or a plan is committed, a different model is asked
  to refute it. Such reviews stopped several bad plans (shipping on fork memory samples instead of a memory rule,
  among others) and found a real failure class in a checker design (Wurzellos-Stempel: a certificate checker that does
  not pin the last lemma to the theorem's bound accepts the empty list).
- **Measure, do not assume.** Every speed or memory claim carries its machine class, its pairing (same cover, same
  pinned cores) and its receipt. Kill times, loaded-machine walls and cross-host walls without a factor are not data.
- **Model-free where possible.** Routine chains (polish, render, measure) belong in scripts and conveyors;
  model lanes get the rows the chain cannot do, with numbers.
- **Names.** New tools get a short funny name used as "Name (plain description)", so texts stay readable and nobody
  has to guess what a codename means.
