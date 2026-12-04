# desk/ : be a polite client of the desk

The desk at pequalnp.com hands out rows (steps, gaps) and the hub repository judges the files. Both are shared by
many contributors. This toolkit has no desk client on purpose; these are the rules our own sending followed, and the
one read-only tool we share.

## Rules

1. **Always hold a live lease** for the row you send, and keep it alive while you work, as the desk's instructions say.
   Since 30 Nov 2026 a proof sent without a lease earns no points; a lapsed lease is the same as none.
2. **One pull request per unit**: one branch, one commit, one file, exactly the file the desk named
   (`lean/PEqualNP/Outside/V_meta_<id>__k<v>.lean` for a value row). Nothing else in the PR. Then tell the desk
   (`release ... reason=submitted`).
3. **At most one desk request every 2 seconds**, from all your agents together. A 1-second pacer drew an HTTP 429
   after 44 calls in one minute; at 2 seconds it never happened again.
4. **At most 3 new steps at a time.** Finish or release before you take more. Release rows you will not finish, with
   the reason the desk offers (for a statement you believe false: `statement_seems_false`, see `refutations/`).
5. **Gate before you send.** A file that fails on the hub costs the hub's runners and your row. Run the gates in
   `gate/` first; the hub's checker is the only verdict that counts.
6. **Keep the credits.** Files built on other contributors' hub PRs contain their Apache-2.0 code:
   keep the SPDX block and the credit lines.

The hub's own rules are in its `CONTRIBUTING.md` (one file per PR, plain-file rules, imports, no `sorry`, no axioms
beyond `propext`, `Classical.choice`, `Quot.sound`, no `native_decide`). The PR description, title and comments are
not read; only the file is.

## Pünktlizähler (read-only points reader)

```bash
python3 desk/puenktlizaehler.py <your handle>
# 09:12 board generated 08:10Z: #1 ... | #2 ... | #3 ... | #4 ... | #17 you 12345 (+420 in 30 min)
```

Two plain GETs to the public data site (`head.json`, then the contributors board it names); prints the top four and
your own row with the change since the last reading; appends to `~/.pnp-points-history.tsv`. No login, no desk call.
One reading every few minutes is plenty.
