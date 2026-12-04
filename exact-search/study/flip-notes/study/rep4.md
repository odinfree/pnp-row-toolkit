### 4x4, 192 class reps x 16 flips

#### kind c (with NOT); pairs 2640, both sides complete enumerations: 2158
- #minimal NF circuits per grid: median 4, max 78, unique (1 circuit): 49/173 (28%); distinct node sets median 4
- core (nodes in all minimal circuits) size: median 1; core = output only: 104/173 (60%)

  ADDING a 1 (1085 flips):
  - dk = k(A')-k(A): {-3: 11, -2: 91, -1: 128, 0: 233, 1: 307, 2: 315}
  - edit cost (gates of best A' circuit not in A circuit): {0: 19, 1: 135, 2: 455, 3: 343, 4: 69, 5: 44, 6: 15, 7: 3, 8: 2}
  - extension: some min circuit of A is contained in some min circuit of A': 229/1085 (21%); new gates then: {1: 23, 2: 206}
  - reverse containment (A' circuit inside A circuit): 19/1085 (2%)
  - core: core(A) and core(A') share a non-output node: 128/1085 (12%); core(A) xor cell meets core(A'): 1072/1085 (99%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 90, 2: 626, 3: 158, 4: 39, 5: 33, 6: 15, 7: 26, 8: 20, 9: 22, 10: 13, 11: 25, 12: 6, 13: 8, 15: 3, 16: 1}; mean 3.14
  - rewrite cost <= 2: 716/1085 (66%), <= 3: 874/1085 (81%), >= 5 ("global"): 172/1085 (16%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.41
  - top rewrite signatures (151 distinct):
        191  O:+N- ; new:A(xu,yv)
        112  new:A(xu,yv) ; new:O(K,N)
         80  A:+N-x* ; new:O(x*,xu)
         69  A:+N-y* ; new:O(y*,yv)
         55  A:+N-D ; del:O ; new:N(x*)
         41  O:+-D ; del:A
         38  A:+x*-D ; del:O
         35  O:+xu-
         21  O:+yv-D ; del:A ; del:N
         16  A:+yv-x*
  - min #NOT changes: {-1: 105, 0: 841, 1: 137, 2: 2}
  - some min circuit of A and of A' have the same set of NOTed functions: 718/1085 (66%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    53  dk -1.81  rw 2.60  ext 0.00
      -1   152  dk -0.70  rw 3.62  ext 0.00
      +0   369  dk 0.21  rw 3.91  ext 0.05
      +1   271  dk 1.04  rw 2.81  ext 0.24
      +2   240  dk 1.82  rw 2.15  ext 0.60
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      340  dk -0.66  rw 3.83  ext 0.00
      twin/empty       179  dk 1.72  rw 2.21  ext 0.55
      twin/plain       173  dk 0.46  rw 3.36  ext 0.01
      plain/empty      119  dk 0.66  rw 3.75  ext 0.07
      twin/twin         94  dk 1.91  rw 2.26  ext 0.59
      empty/empty       68  dk 1.49  rw 2.03  ext 0.68
      empty/plain       50  dk 0.46  rw 2.86  ext 0.08
      plain/twin        43  dk 0.58  rw 3.37  ext 0.00
      empty/twin        19  dk 1.32  rw 2.37  ext 0.79

  REMOVING a 1 (1073 flips):
  - dk = k(A')-k(A): {-2: 119, -1: 192, 0: 255, 1: 221, 2: 261, 3: 25}
  - edit cost (gates of best A' circuit not in A circuit): {0: 75, 1: 72, 2: 290, 3: 389, 4: 180, 5: 39, 6: 19, 7: 5, 8: 4}
  - extension: some min circuit of A is contained in some min circuit of A': 48/1073 (4%); new gates then: {2: 23, 3: 25}
  - reverse containment (A' circuit inside A circuit): 75/1073 (7%)
  - core: core(A) and core(A') share a non-output node: 85/1073 (8%); core(A) xor cell meets core(A'): 1068/1073 (100%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 51, 2: 526, 3: 243, 4: 51, 5: 41, 6: 15, 7: 32, 8: 29, 9: 33, 10: 16, 11: 20, 12: 5, 13: 6, 15: 3, 16: 2}; mean 3.43
  - rewrite cost <= 2: 577/1073 (54%), <= 3: 820/1073 (76%), >= 5 ("global"): 202/1073 (19%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.69
  - top rewrite signatures (166 distinct):
        119  O:+N- ; new:A(xu,yv)
        100  O:+-D ; del:A
         76  A:+x*-D ; del:O
         63  A:+N-D ; del:N ; new:O(x*,x*)
         55  O:+N-yv ; new:A(N,yv) ; new:N(xu)
         54  A:+N-x* ; new:O(x*,xu)
         34  N:+N-y* ; new:A(xu,yv) ; new:O(N,y*)
         28  A:+y*-D ; del:O
         27  A:+N-y* ; new:O(y*,yv)
         25  new:A(K,N) ; new:A(xu,yv) ; new:N(N)
  - min #NOT changes: {-2: 6, -1: 169, 0: 744, 1: 154}
  - some min circuit of A and of A' have the same set of NOTed functions: 490/1073 (46%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    54  dk -1.89  rw 2.35  ext 0.00
      -1   156  dk -0.92  rw 3.18  ext 0.00
      +0   365  dk -0.02  rw 4.13  ext 0.01
      +1   266  dk 0.91  rw 3.42  ext 0.15
      +2   232  dk 1.72  rw 2.75  ext 0.02
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      364  dk -0.90  rw 3.78  ext 0.00
      twin/plain       181  dk 0.10  rw 3.62  ext 0.00
      twin/full        160  dk 1.83  rw 2.83  ext 0.14
      plain/full       103  dk 0.73  rw 3.79  ext 0.02
      twin/twin         94  dk 1.74  rw 2.34  ext 0.00
      full/full         65  dk 1.69  rw 3.78  ext 0.25
      plain/twin        47  dk 0.15  rw 4.26  ext 0.00
      full/plain        42  dk 0.52  rw 2.45  ext 0.00
      full/twin         17  dk 1.53  rw 2.12  ext 0.41

#### kind m (monotone); pairs 2954, both sides complete enumerations: 2936
- #minimal NF circuits per grid: median 4, max 288, unique (1 circuit): 48/187 (26%); distinct node sets median 4
- core (nodes in all minimal circuits) size: median 1; core = output only: 142/187 (76%)

  ADDING a 1 (1473 flips):
  - dk = k(A')-k(A): {-6: 2, -5: 3, -4: 7, -3: 39, -2: 92, -1: 106, 0: 333, 1: 485, 2: 406}
  - edit cost (gates of best A' circuit not in A circuit): {0: 47, 1: 119, 2: 689, 3: 515, 4: 61, 5: 18, 6: 7, 7: 13, 8: 4}
  - extension: some min circuit of A is contained in some min circuit of A': 189/1473 (13%); new gates then: {2: 189}
  - reverse containment (A' circuit inside A circuit): 47/1473 (3%)
  - core: core(A) and core(A') share a non-output node: 67/1473 (5%); core(A) xor cell meets core(A'): 1460/1473 (99%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 82, 2: 819, 3: 155, 4: 108, 5: 115, 6: 81, 7: 14, 8: 15, 9: 35, 10: 3, 11: 1, 12: 9, 13: 18, 14: 9, 15: 5, 16: 3, 17: 1}; mean 3.30
  - rewrite cost <= 2: 901/1473 (61%), <= 3: 1056/1473 (72%), >= 5 ("global"): 309/1473 (21%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.48
  - top rewrite signatures (168 distinct):
        317  O:+N- ; new:A(xu,yv)
        136  A:+N-x* ; new:O(x*,xu)
        132  A:+N-y* ; new:O(y*,yv)
         76  new:A(xu,yv) ; new:O(K,N)
         43  del:A ; del:O
         35  O:+yv-D ; del:A ; del:O
         33  O:+Nxu-D ; del:A ; del:O ; new:A(K,x*)
         29  O:+yv-
         28  O:+Nyv-D ; del:A ; del:O ; new:A(K,y*)
         26  A:+N-x* ; O:+N-x*xu ; new:O(x*,xu)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    64  dk -1.58  rw 4.45  ext 0.00
      -1   199  dk -0.59  rw 3.28  ext 0.00
      +0   573  dk 0.35  rw 3.78  ext 0.02
      +1   363  dk 1.01  rw 3.20  ext 0.12
      +2   274  dk 1.78  rw 2.18  ext 0.48
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      566  dk -0.38  rw 4.17  ext 0.00
      twin/plain       231  dk 0.66  rw 3.37  ext 0.01
      twin/empty       195  dk 1.70  rw 2.52  ext 0.46
      plain/empty      148  dk 0.98  rw 2.42  ext 0.01
      twin/twin        128  dk 1.78  rw 2.50  ext 0.29
      empty/empty       70  dk 1.54  rw 1.77  ext 0.70
      plain/twin        65  dk 0.55  rw 3.63  ext 0.00
      empty/plain       51  dk 0.57  rw 2.39  ext 0.00
      empty/twin        19  dk 1.05  rw 3.58  ext 0.53

  REMOVING a 1 (1463 flips):
  - dk = k(A')-k(A): {-2: 177, -1: 396, 0: 346, 1: 222, 2: 201, 3: 98, 4: 16, 5: 5, 6: 2}
  - edit cost (gates of best A' circuit not in A circuit): {0: 69, 1: 136, 2: 566, 3: 488, 4: 115, 5: 54, 6: 23, 7: 9, 8: 3}
  - extension: some min circuit of A is contained in some min circuit of A': 73/1463 (5%); new gates then: {2: 62, 3: 11}
  - reverse containment (A' circuit inside A circuit): 69/1463 (5%)
  - core: core(A) and core(A') share a non-output node: 77/1463 (5%); core(A) xor cell meets core(A'): 1458/1463 (100%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 88, 2: 551, 3: 299, 4: 170, 5: 139, 6: 90, 7: 23, 8: 8, 9: 48, 10: 4, 11: 4, 12: 10, 13: 17, 14: 4, 15: 2, 16: 5, 17: 1}; mean 3.60
  - rewrite cost <= 2: 639/1463 (44%), <= 3: 938/1463 (64%), >= 5 ("global"): 355/1463 (24%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.57
  - top rewrite signatures (178 distinct):
        166  O:+-D ; del:A
        140  A:+x*-D ; del:O
         82  A:+y*-D ; del:O
         59  O:+N-yv ; new:A(N,yv) ; new:O(x*,x*,x*)
         52  O:+N-yv ; new:A(N,yv) ; new:O(x*,x*)
         45  A:+N-D ; del:O ; new:O(x*,x*)
         38  A:+N-D ; del:O ; new:A(xu,y*) ; new:O(N,x*)
         36  A:+K-D ; del:O
         34  A:+N-D ; del:O ; new:A(xu,y*) ; new:O(N,x*,x*)
         34  O:+-yv
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    61  dk -1.80  rw 2.31  ext 0.00
      -1   205  dk -0.98  rw 3.28  ext 0.00
      +0   556  dk -0.26  rw 3.79  ext 0.05
      +1   359  dk 0.70  rw 3.27  ext 0.13
      +2   282  dk 1.67  rw 4.16  ext 0.00
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      554  dk -1.07  rw 2.97  ext 0.00
      twin/plain       229  dk -0.43  rw 3.10  ext 0.00
      twin/full        189  dk 2.30  rw 3.50  ext 0.25
      plain/full       150  dk 1.08  rw 5.49  ext 0.12
      twin/twin        136  dk 0.97  rw 4.91  ext 0.00
      plain/twin        69  dk -0.30  rw 2.74  ext 0.00
      full/full         66  dk 2.97  rw 4.26  ext 0.12
      full/plain        51  dk 0.49  rw 4.63  ext 0.00
      full/twin         19  dk 1.68  rw 2.68  ext 0.00
