# Rules for heavy-row lanes

Cleaned from the rules file our heavy lanes worked under (state of 4 Dec 2026, about 08:40 CET). Machine names,
addresses and people are replaced by roles: the **owner** (the human who leases and sends, or delegates it), the
**coordinator** (the lane that leases and sends), the **lane manager** (routes rows and blockers), the **gate
machine** (pregate and H790 gate, nothing else), the **box** (many-core search machine). Each rule carries the reason
it was written.

1. **Claim first.** Take a lock before work (we used `mkdir CLAIMS/<row>` plus an owner file `<lane> <UTC>`; mkdir
   wins races). Before working, check: the claim is still yours, the row is offerable, no PR is open for it, it is not
   on main. A row with an open PR or already on main is not worked. Do not start a fresh search on a row someone
   else holds while you have free rows.
2. **Method.** The default for S6-ONE rows is the cover prover and its polish chain. Rows the
   prover missed, and S6-ANY rows, need a construction, not a rerun. Give a new tool or construction a name and write
   "Name (plain description)" wherever it appears.
3. **Compute.** At most 2 local jobs per lane on a shared machine; heavy jobs go through the scheduler with honest
   cores and memory (nothing kills an overshoot, it just takes memory from everyone else). No searches, renders or
   timing runs on the gate machine: its cores feed the gates. Lean jobs declare their real memory (about 12 GB each).
4. **Priority.** Render, polish and measure of a solved row first; cover screens of unsolved rows second;
   exploration and refutations last.
5. **File quality gate before any drop to the pregate.** (a) size < 524,000 bytes; (b) `gate/hdrcheck.py` OK, theorem
   header verbatim; (c) no `sorry`, no axioms beyond the standard three; (d) a cheap clean compile check with zero
   errors and warnings. Your own 2-thread plain timing is not required: the pregate is the timing seat.
   - **5a Memory.** Run the -j2 plain of the exact file to completion with a kill at 10 GiB (`runner/qrss.sh`). Drop
     only if the completed peak is < 9.7 GiB, the wall is about <= 375 s gate-machine equivalent, and there are zero
     warnings other than `style.nameCheck`. Write the measured peak into the bundle's PROVENANCE. (Reason: peaks of
     8.5-10 GiB were a coin flip on the hub; the gate machine re-runs 8.5-9.7 GiB files solo and its 11.8 GiB cap decides.)
   - **5b Wall.** Three ways: (1) projection, if the file is a re-render or node cut of a file the pregate completed
     (real CPU seconds and AXIOMS-OK, not a kill time) and the projected wall is <= 340 s with a measured factor
     (OPT6b template: S6-ONE 1.17x, S6-ANY 1.77x; node cuts proportional); (2) a plain on a second x86 host with a
     measured factor to the gate machine, read in bands: <= 340 s sure, 340-400 s let the pregate decide, > 400 s no;
     (3) a measuring drop straight into the pregate while its queue holds <= 2 bundles (write "measuring drop" in
     PROVENANCE).
   - **5c Kill times are not walls.** Exit 143 with CPU < 1 s and a peak near 851 MB is a watchdog kill.
6. **Pace.** No pause at night. While jobs run: one blocking wait, prepare the next step; no polling loops, no idle
   "done".
7. **Limits.** Stop everything on any warning from the desk or the hub's checker about your account, PRs or files, and
   tell the lane manager. A failure of your own tools (fixture error, guard refusal, a returned pregate) stops only that
   file: withhold it, move it to an attic, note it in STATE.md, continue with other rows. Move, never delete. Nothing
   that needs the owner's identity or money without the owner's yes. Messages only when the receiver cannot work
   without them.
8. **Context diet.** Never print whole files or long logs (`tail -n 40`, `head -c 2000`, `grep`, `jq` on fields); send
   job output to files and read the verdict lines. Keep STATE.md current (<= 120 lines: rows, state, next step, job
   ids, tool paths). At half the context window: write the handoff and ask for a fresh session (SWAP-AT-HALF-CONTEXT.md).
9. **Templates.** Render with the fastest template whose file fits; measure, do not assume. Default since 4 Dec 07:20
   CET: OPT7-slim-strip + OPT6c, split renders only (every unsplit render tried was killed at 10 GiB). OPT6b only
   where slim-strip cannot be used. OPT6d only where bytes bind.
10. **First file of anything new.** The first file made with a new template or byte pass must pass the pregate and
    the gate (and, for a kernel change, be accepted by the hub) before other files of that kind ship. Drops may wait in
    the pregate meanwhile. OPT7-family files: pregate line 355 s (their gate/pregate ratio was 2.20, OPT6b 1.89-2.07).
11. **Superseding a queued bundle.** Never overwrite in place and never drop a second bundle for the same row while one
    is in flight: rename the old one to `returned/<row>.superseded-<UTC>` while it is still queued, then drop the new
    one (upload to a dot-directory, then rename atomically).
