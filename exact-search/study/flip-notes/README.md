# Single-cell flip operator (3 Dec 2026)

Source data: the repo's exact tables data/exact/s3x3, s3x4, s4x4 (all grids, exact m and c; 4x4 flips touching the ~57k inexact entries were skipped). Script flip.py, raw output out44.txt.

Proved (one line each):
- Adding a 1 at (u,v): A or (x_u and y_v). That is +2 gates for both m and c.
- Removing a 1, with NOT: A and NOT(x_u and y_v). That is +3 gates, so every flip moves c by at most 3.
- Removing a 1, monotone: A and (X_{!=u} or Y_{!=v}). That is +(r+q-2) gates.

Data (adding a 1; removing a 1 is the reverse):
- Over 4x4, dm ranges over [-6,+2] and dc over [-3,+2]. The monotone removal cost r+q-2 = 6 is attained.
- The change in gap per flip is within +-1 at 3x3, +-2 at 3x4 and +-3 at 4x4. That is the full budget r+q-5 each time.
- Distribution at 4x4: 51% of flips leave the gap unchanged, 43% change it by 1, 5.4% by 2, 0.13% by 3.
- The maximum gap over all grids is exactly r+q-5 for 3x3, 3x4, 3x5, 4x4 and 4x5 (1, 2, 3, 3, 4).

Reading:
- Flips are not chaos. Adding a 1 is cheap both ways; removing a 1 is cheap only with NOT.
- The gap is not an invariant that a sequence of flips can track, because one flip can use the whole budget.
- U says that many removals must share their complements (prefix and suffix chains). That is the corner-chain / carried-set piece again.
