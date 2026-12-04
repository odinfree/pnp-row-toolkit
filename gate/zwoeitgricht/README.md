# gate/zwoeitgricht/ : Zwöitgricht (second gate: one hub-timing run of the hub's checker step in your fork)

Idea of the owner, 4 Dec 2026, built the same night. A heavy file that our H790 gate rejects narrowly (own gate wall
790 < w <= 850 s, or a wall voided twice by machine load) gets ONE run of the hub's own checker job on GitHub Actions
in your public fork. If the checker step is ACCEPTED in <= 1,050 s (150 s left for runner variance under the hub's
1,200 s), the file is treated like a gated file. The H790 cap itself stays at 790 s.

## Files

| File | What | Status |
|---|---|---|
| `hubtiming.yml` | push-triggered copy of the check job of the hub's `.github/workflows/authoritative.yml` at a pinned commit; everything from "THE PREPARED BASE" through "Run the BASE checker on the file" is byte-identical to the hub file; the pull-request read is replaced by reading the file and the row record from the pushed branch | modified Apache-2.0 hub file; re-cut before use |
| `head.yml`, `tail.yml` | our own parts of it (header and the verdict step) | ours |
| `zwoeitgricht.sh` | one-shot driver: takes todo lines, pushes one opaque branch per file, waits, reads the checker step time and verdict, deletes the branch, writes a verdict line, keeps a ledger | generalised, not re-run after generalisation |

## Use

```bash
export ZG_FORK_REPO=<you>/pequalnp-proofs ZG_GIT_NAME=<you> ZG_GIT_EMAIL=<your GitHub noreply address>
mkdir -p ~/.zwoeitgricht/inbox/todo ~/.zwoeitgricht/records
cp record.json ~/.zwoeitgricht/records/L-meta-<id>.json
printf 'L-meta-<id>\t<sha256>\t/abs/path/V_meta_<id>__k<v>.lean\t<gate wall>\tnear-miss\n' > ~/.zwoeitgricht/inbox/todo/L-meta-<id>-<sha8>.tsv
DRYRUN=1 gate/zwoeitgricht/zwoeitgricht.sh       # builds the commit, prints the tree, pushes nothing
gate/zwoeitgricht/zwoeitgricht.sh                # every 5 min until the verdict is in ~/.zwoeitgricht/inbox/verdict/
```

Verdict lines: `PASS <secs> <run url>` or `FAIL <secs|TIMEOUT|NA|FAULT> <run url> [reason]`. Ledger:
`~/.zwoeitgricht/ZWOEITGRICHT-LEDGER.tsv`. Stop launching: `touch ~/.zwoeitgricht/ZWOEITGRICHT-STOP`.

## Rules we kept

- At most 4 fork runs at once, at most about 150 GitHub API calls per hour, no PRs, never touch the hub repository,
  no secrets in the workflow. Branch names are opaque (`zg/<8 hex>`, no row id) and the branch is deleted right after
  its run, so the file is public only while it runs.
- One run per file (sha256). Skip rows that are merged on the hub or have an open PR.
- One TIMELIMIT or FAULT on the real hub for a file shipped this way ends the practice.
- The driver refuses to launch when the hub's `authoritative.yml` changed (`AUTH_BLOB`). Then re-cut `hubtiming.yml`:
  take the hub's current file, keep its check job from "THE PREPARED BASE" through "Run the BASE checker on the file"
  byte-identical, and put `head.yml` before and `tail.yml` after it; update `AUTH_BLOB` and `BASE_SHA`.

## Measured

- Control file: fork checker step 676 s, the same file on the hub 699 s (0.975).
- 12 files rejected by our gate (own gate 803 s to over 1,200 s under load): all ACCEPTED in the fork within 1,200 s;
  worst fork/gate ratio 1.41. That is why the gate cap stayed at 790 s and only near misses go to the fork.
- First shipped row: own gate 795.13 s, fork step 766 s, accepted by the hub.
- A companion probe, Ränzlimässer (hub memory probe: one fork run that reads the checker's peak memory against its
  12.6 GiB limit), showed files peaking at 8.5-10 GiB in a plain build to be a coin flip on the hub: a memory rule
  (gate/README.md) replaced shipping on fork samples.
