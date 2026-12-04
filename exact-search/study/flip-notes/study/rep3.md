### 3x3, all 512 grids x 9 flips

#### kind c (with NOT); pairs 4608, both sides complete enumerations: 4608
- #minimal NF circuits per grid: median 4.0, max 38, unique (1 circuit): 132/512 (26%); distinct node sets median 3.0
- core (nodes in all minimal circuits) size: median 1.0; core = output only: 368/512 (72%)

  ADDING a 1 (2304 flips):
  - dk = k(A')-k(A): {-3: 81, -2: 432, -1: 360, 0: 270, 1: 666, 2: 495}
  - edit cost (gates of best A' circuit not in A circuit): {0: 297, 1: 576, 2: 747, 3: 648, 4: 36}
  - extension: some min circuit of A is contained in some min circuit of A': 441/2304 (19%); new gates then: {1: 54, 2: 387}
  - reverse containment (A' circuit inside A circuit): 297/2304 (13%)
  - core: core(A) and core(A') share a non-output node: 18/2304 (1%); core(A) xor cell meets core(A'): 2250/2304 (98%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 135, 2: 1611, 3: 189, 5: 225, 6: 72, 8: 36, 9: 36}; mean 2.64
  - rewrite cost <= 2: 1746/2304 (76%), <= 3: 1935/2304 (84%), >= 5 ("global"): 369/2304 (16%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.17
  - top rewrite signatures (33 distinct):
        270  A:+N-y* ; new:N(y*)
        234  O:+N- ; new:A(xu,yv)
        225  new:A(xu,yv) ; new:O(K,N)
        198  A:+N-x* ; new:N(x*)
        162  O:+-D ; del:A
        126  O:+yv-D ; del:A
        126  O:+xu-D ; del:A
         90  del:A ; del:N
         81  del:A ; del:A ; del:N
         72  N:+N-x*y*y* ; new:A(x*,yv) ; op:O>N
  - min #NOT changes: {-1: 198, 0: 1710, 1: 396}
  - some min circuit of A and of A' have the same set of NOTed functions: 1890/2304 (82%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2   225  dk -1.60  rw 2.44  ext 0.00
      -1   486  dk -0.81  rw 2.30  ext 0.00
      +0   882  dk 0.07  rw 3.28  ext 0.11
      +1   486  dk 0.93  rw 2.26  ext 0.33
      +2   225  dk 1.92  rw 1.96  ext 0.80
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      936  dk -1.03  rw 2.65  ext 0.00
      plain/empty      243  dk 0.15  rw 3.33  ext 0.07
      empty/plain      243  dk 0.15  rw 3.33  ext 0.07
      empty/twin       189  dk 1.48  rw 2.43  ext 0.62
      twin/empty       189  dk 1.48  rw 2.43  ext 0.62
      empty/empty      144  dk 1.88  rw 1.94  ext 0.94
      plain/twin       144  dk 0.38  rw 2.25  ext 0.00
      twin/plain       144  dk 0.38  rw 2.25  ext 0.00
      twin/twin         72  dk 2.00  rw 2.00  ext 0.50

  REMOVING a 1 (2304 flips):
  - dk = k(A')-k(A): {-2: 495, -1: 666, 0: 270, 1: 360, 2: 432, 3: 81}
  - edit cost (gates of best A' circuit not in A circuit): {0: 441, 1: 225, 2: 1161, 3: 441, 4: 36}
  - extension: some min circuit of A is contained in some min circuit of A': 297/2304 (13%); new gates then: {2: 216, 3: 81}
  - reverse containment (A' circuit inside A circuit): 441/2304 (19%)
  - core: core(A) and core(A') share a non-output node: 18/2304 (1%); core(A) xor cell meets core(A'): 2250/2304 (98%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 135, 2: 1611, 3: 189, 5: 225, 6: 72, 8: 36, 9: 36}; mean 2.64
  - rewrite cost <= 2: 1746/2304 (76%), <= 3: 1935/2304 (84%), >= 5 ("global"): 369/2304 (16%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.24
  - top rewrite signatures (37 distinct):
        306  O:+-D ; del:A
        234  A:+y*-D ; del:N
        234  A:+x*-D ; del:N
        189  del:A ; del:O
        162  O:+N- ; new:A(xu,yv)
        126  O:+N-xu ; new:A(xu,y*)
        126  O:+N-yv ; new:A(x*,yv)
         81  new:A(K,N) ; new:A(xu,yv) ; new:N(N)
         72  O:+x*x*y*-D ; del:A ; op:N>O
         72  O:+x*y*y*-D ; del:A ; op:N>O
  - min #NOT changes: {-1: 396, 0: 1710, 1: 198}
  - some min circuit of A and of A' have the same set of NOTed functions: 1890/2304 (82%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2   225  dk -1.92  rw 1.96  ext 0.00
      -1   486  dk -0.93  rw 2.26  ext 0.00
      +0   882  dk -0.07  rw 3.28  ext 0.15
      +1   486  dk 0.81  rw 2.30  ext 0.26
      +2   225  dk 1.60  rw 2.44  ext 0.16
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      936  dk -1.40  rw 2.72  ext 0.00
      full/plain       243  dk 0.63  rw 3.07  ext 0.15
      plain/full       243  dk 0.63  rw 3.07  ext 0.15
      full/twin        189  dk 1.52  rw 2.10  ext 0.24
      twin/full        189  dk 1.52  rw 2.10  ext 0.24
      plain/twin       144  dk -0.88  rw 2.38  ext 0.00
      twin/plain       144  dk -0.88  rw 2.38  ext 0.00
      full/full        144  dk 2.44  rw 3.00  ext 0.69
      twin/twin         72  dk 2.00  rw 2.00  ext 0.50

#### kind m (monotone); pairs 4608, both sides complete enumerations: 4608
- #minimal NF circuits per grid: median 2.0, max 29, unique (1 circuit): 228/512 (45%); distinct node sets median 2.0
- core (nodes in all minimal circuits) size: median 1.0; core = output only: 341/512 (67%)

  ADDING a 1 (2304 flips):
  - dk = k(A')-k(A): {-4: 45, -3: 36, -2: 432, -1: 297, 0: 261, 1: 630, 2: 603}
  - edit cost (gates of best A' circuit not in A circuit): {0: 297, 1: 468, 2: 1143, 3: 396}
  - extension: some min circuit of A is contained in some min circuit of A': 351/2304 (15%); new gates then: {2: 351}
  - reverse containment (A' circuit inside A circuit): 297/2304 (13%)
  - core: core(A) and core(A') share a non-output node: 108/2304 (5%); core(A) xor cell meets core(A'): 2250/2304 (98%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 207, 2: 1593, 3: 144, 4: 72, 5: 252, 9: 36}; mean 2.47
  - rewrite cost <= 2: 1800/2304 (78%), <= 3: 1944/2304 (84%), >= 5 ("global"): 288/2304 (12%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.10
  - top rewrite signatures (29 distinct):
        414  O:+N- ; new:A(xu,yv)
        297  del:A ; del:O
        270  A:+N-y* ; new:O(y*,yv)
        198  A:+N-x* ; new:O(x*,xu)
        144  new:A(xu,yv) ; new:O(K,N)
        126  O:+xu-D ; del:A
         90  O:+yv-D ; del:A
         81  O:+xu-
         81  O:+yv-
         72  O:+xu-D ; del:A ; del:O
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2   225  dk -1.32  rw 2.80  ext 0.00
      -1   486  dk -0.89  rw 2.30  ext 0.00
      +0   882  dk 0.27  rw 2.16  ext 0.07
      +1   486  dk 0.93  rw 3.30  ext 0.22
      +2   225  dk 1.92  rw 1.96  ext 0.80
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      936  dk -0.97  rw 2.31  ext 0.00
      plain/empty      243  dk 0.37  rw 2.44  ext 0.00
      empty/plain      243  dk 0.37  rw 2.44  ext 0.00
      empty/twin       189  dk 1.38  rw 2.81  ext 0.48
      twin/empty       189  dk 1.38  rw 2.81  ext 0.48
      empty/empty      144  dk 1.88  rw 1.94  ext 0.94
      plain/twin       144  dk 0.62  rw 3.00  ext 0.00
      twin/plain       144  dk 0.62  rw 3.00  ext 0.00
      twin/twin         72  dk 2.00  rw 2.00  ext 0.50

  REMOVING a 1 (2304 flips):
  - dk = k(A')-k(A): {-2: 603, -1: 630, 0: 261, 1: 297, 2: 432, 3: 36, 4: 45}
  - edit cost (gates of best A' circuit not in A circuit): {0: 351, 1: 360, 2: 1125, 3: 396, 4: 36, 5: 36}
  - extension: some min circuit of A is contained in some min circuit of A': 297/2304 (13%); new gates then: {2: 297}
  - reverse containment (A' circuit inside A circuit): 351/2304 (15%)
  - core: core(A) and core(A') share a non-output node: 108/2304 (5%); core(A) xor cell meets core(A'): 2250/2304 (98%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 207, 2: 1593, 3: 144, 4: 72, 5: 252, 9: 36}; mean 2.47
  - rewrite cost <= 2: 1800/2304 (78%), <= 3: 1944/2304 (84%), >= 5 ("global"): 288/2304 (12%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.12
  - top rewrite signatures (35 distinct):
        414  O:+-D ; del:A
        270  A:+y*-D ; del:O
        198  A:+x*-D ; del:O
        180  del:A ; del:O
        126  O:+N-yv ; new:A(x*,yv)
         90  O:+N-xu ; new:A(xu,y*)
         81  O:+-yv
         81  O:+-xu
         72  O:+N-xu ; new:A(N,xu) ; new:O(y*,y*)
         72  O:+N-yv ; new:A(N,yv) ; new:O(x*,x*)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2   225  dk -1.92  rw 1.96  ext 0.00
      -1   486  dk -0.93  rw 3.30  ext 0.00
      +0   882  dk -0.27  rw 2.16  ext 0.15
      +1   486  dk 0.89  rw 2.30  ext 0.33
      +2   225  dk 1.32  rw 2.80  ext 0.00
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      936  dk -1.60  rw 1.88  ext 0.00
      full/plain       243  dk 0.56  rw 3.81  ext 0.15
      plain/full       243  dk 0.56  rw 3.81  ext 0.15
      full/twin        189  dk 1.71  rw 2.29  ext 0.43
      twin/full        189  dk 1.71  rw 2.29  ext 0.43
      plain/twin       144  dk -1.00  rw 1.88  ext 0.00
      twin/plain       144  dk -1.00  rw 1.88  ext 0.00
      full/full        144  dk 2.81  rw 3.25  ext 0.44
      twin/twin         72  dk 1.00  rw 3.00  ext 0.00
