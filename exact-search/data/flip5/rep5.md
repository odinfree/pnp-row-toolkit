### 5x5

#### kind c (with NOT); pairs 4898, both sides complete enumerations: 1799
- #minimal NF circuits per grid: median 5.0, max 289, unique (1 circuit): 80/444 (18%); distinct node sets median 5.0
- core (nodes in all minimal circuits) size: median 2.0; core = output only: 179/444 (40%)

  ADDING a 1 (941 flips):
  - dk = k(A')-k(A): {-3: 2, -2: 24, -1: 134, 0: 277, 1: 386, 2: 118}
  - edit cost (gates of best A' circuit not in A circuit): {0: 7, 1: 18, 2: 202, 3: 448, 4: 100, 5: 77, 6: 47, 7: 20, 8: 20, 9: 2}
  - extension: some min circuit of A is contained in some min circuit of A': 34/941 (4%); new gates then: {1: 6, 2: 28}
  - reverse containment (A' circuit inside A circuit): 7/941 (1%)
  - core: core(A) and core(A') share a non-output node: 182/941 (19%); core(A) xor cell meets core(A'): 941/941 (100%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 35, 2: 439, 3: 86, 4: 42, 5: 64, 6: 58, 7: 16, 8: 36, 9: 39, 10: 14, 11: 44, 12: 19, 13: 13, 14: 14, 15: 7, 16: 7, 17: 4, 18: 4}; mean 4.60
  - rewrite cost <= 2: 474/941 (50%), <= 3: 560/941 (60%), >= 5 ("global"): 339/941 (36%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.72
  - top rewrite signatures (238 distinct):
        110  O:+N- ; new:A(xu,yv)
         96  A:+N-x* ; new:O(x*,xu)
         75  A:+N-y* ; new:O(y*,yv)
         33  A:+N-K ; new:O(K,xu)
         21  O:+xu-
         20  O:+N-DD ; del:A ; del:A ; del:N ; new:A(N,N) ; new:N(N) ; new:O(x*,y*) ; new:O(xu,y*)
         20  A:+x*-D ; del:O
         19  A:+N-x* ; new:O(x*,yv)
         19  A:+N-D ; del:O ; new:O(K,x*)
         17  A:+N-K ; new:O(K,yv)
  - min #NOT changes: {-1: 58, 0: 791, 1: 92}
  - some min circuit of A and of A' have the same set of NOTed functions: 590/941 (63%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    18  dk -1.33  rw 4.17  ext 0.00
      -1   119  dk -0.82  rw 5.13  ext 0.00
      +0   448  dk 0.23  rw 5.52  ext 0.00
      +1   272  dk 1.07  rw 3.60  ext 0.02
      +2    84  dk 1.90  rw 2.33  ext 0.33
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      431  dk -0.09  rw 5.39  ext 0.00
      twin/plain       182  dk 0.75  rw 4.33  ext 0.00
      plain/empty      101  dk 0.43  rw 4.71  ext 0.00
      plain/twin        74  dk 1.05  rw 4.51  ext 0.03
      twin/empty        70  dk 1.49  rw 2.71  ext 0.26
      twin/twin         40  dk 1.90  rw 2.70  ext 0.10
      empty/plain       28  dk 0.39  rw 3.11  ext 0.00
      empty/empty       11  dk 1.91  rw 2.00  ext 0.73
      empty/twin         4  dk 1.00  rw 1.00  ext 0.50

  REMOVING a 1 (858 flips):
  - dk = k(A')-k(A): {-2: 59, -1: 228, 0: 294, 1: 218, 2: 56, 3: 3}
  - edit cost (gates of best A' circuit not in A circuit): {0: 13, 1: 56, 2: 238, 3: 180, 4: 184, 5: 91, 6: 48, 7: 10, 8: 27, 9: 11}
  - extension: some min circuit of A is contained in some min circuit of A': 15/858 (2%); new gates then: {2: 12, 3: 3}
  - reverse containment (A' circuit inside A circuit): 13/858 (2%)
  - core: core(A) and core(A') share a non-output node: 154/858 (18%); core(A) xor cell meets core(A'): 858/858 (100%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 23, 2: 299, 3: 109, 4: 57, 5: 67, 6: 62, 7: 21, 8: 36, 9: 53, 10: 17, 11: 35, 12: 15, 13: 13, 14: 15, 15: 9, 16: 7, 17: 8, 18: 12}; mean 5.25
  - rewrite cost <= 2: 322/858 (38%), <= 3: 431/858 (50%), >= 5 ("global"): 370/858 (43%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.70
  - top rewrite signatures (252 distinct):
         83  A:+x*-D ; del:O
         59  O:+-D ; del:A
         41  A:+y*-D ; del:O
         33  A:+K-D ; del:O
         21  O:+N-yv ; new:A(N,yv) ; new:N(xu)
         17  A:+N-x* ; new:O(x*,xu)
         13  O:+N-D ; del:A ; del:N ; new:A(N,yv) ; new:O(x*,x*)
         13  O:+NN-D ; del:A ; del:N ; del:O ; del:O ; new:A(N,y*) ; new:A(xu,y*) ; new:N(x*)
         12  O:+-yv
         11  A:+N-D ; del:N ; new:O(x*,x*,x*)
  - min #NOT changes: {-1: 110, 0: 666, 1: 82}
  - some min circuit of A and of A' have the same set of NOTed functions: 424/858 (49%)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    34  dk -1.82  rw 2.41  ext 0.00
      -1   165  dk -1.05  rw 3.73  ext 0.00
      +0   421  dk -0.05  rw 6.00  ext 0.01
      +1   190  dk 0.95  rw 5.57  ext 0.06
      +2    48  dk 1.42  rw 4.75  ext 0.00
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain      461  dk -0.65  rw 4.81  ext 0.00
      twin/plain       146  dk 0.33  rw 5.62  ext 0.00
      plain/full        63  dk 0.63  rw 6.25  ext 0.02
      twin/full         60  dk 1.37  rw 5.50  ext 0.07
      plain/twin        44  dk 0.50  rw 6.86  ext 0.00
      full/plain        39  dk 0.82  rw 6.03  ext 0.03
      twin/twin         24  dk 1.33  rw 4.17  ext 0.00
      full/twin         14  dk 1.43  rw 4.14  ext 0.43
      full/full          7  dk 2.29  rw 7.14  ext 0.43

#### kind m (monotone); pairs 17806, both sides complete enumerations: 15339
- #minimal NF circuits per grid: median 12, max 1376, unique (1 circuit): 167/1133 (15%); distinct node sets median 12
- core (nodes in all minimal circuits) size: median 1; core = output only: 792/1133 (70%)

  ADDING a 1 (7762 flips):
  - dk = k(A')-k(A): {-5: 2, -4: 6, -3: 56, -2: 183, -1: 706, 0: 3010, 1: 3129, 2: 670}
  - edit cost (gates of best A' circuit not in A circuit): {0: 32, 1: 91, 2: 1479, 3: 4125, 4: 1158, 5: 389, 6: 172, 7: 200, 8: 81, 9: 32, 10: 3}
  - extension: some min circuit of A is contained in some min circuit of A': 143/7762 (2%); new gates then: {2: 143}
  - reverse containment (A' circuit inside A circuit): 32/7762 (0%)
  - core: core(A) and core(A') share a non-output node: 787/7762 (10%); core(A) xor cell meets core(A'): 7762/7762 (100%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 144, 2: 2362, 3: 1332, 4: 773, 5: 498, 6: 889, 7: 355, 8: 229, 9: 246, 10: 177, 11: 33, 12: 163, 13: 199, 14: 153, 15: 76, 16: 70, 17: 30, 18: 16, 19: 12, 20: 5}; mean 4.96
  - rewrite cost <= 2: 2506/7762 (32%), <= 3: 3838/7762 (49%), >= 5 ("global"): 3151/7762 (41%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.88
  - top rewrite signatures (904 distinct):
        634  O:+N- ; new:A(xu,yv)
        445  A:+N-x* ; new:O(x*,xu)
        427  A:+N-y* ; new:O(y*,yv)
        221  A:+N-K ; new:O(K,yv)
        219  A:+N-K ; new:O(K,xu)
        170  A:+N-D ; del:O ; new:O(K,y*)
        170  A:+N-D ; del:O ; new:O(K,x*)
        146  A:+N-x* ; new:O(x*,yv)
        130  A:+N-x* ; O:+N-x*xu ; new:O(x*,xu)
        115  A:+N-D ; del:O ; new:O(K,K)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    66  dk -1.09  rw 7.36  ext 0.00
      -1  1068  dk -0.21  rw 4.98  ext 0.00
      +0  4468  dk 0.33  rw 5.26  ext 0.01
      +1  1908  dk 0.88  rw 4.29  ext 0.03
      +2   252  dk 1.32  rw 3.97  ext 0.17
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain     4446  dk 0.05  rw 5.71  ext 0.00
      twin/plain      1318  dk 0.59  rw 4.90  ext 0.00
      plain/empty      803  dk 1.09  rw 2.71  ext 0.04
      plain/twin       484  dk 0.74  rw 4.71  ext 0.00
      twin/empty       314  dk 1.52  rw 2.67  ext 0.22
      empty/plain      165  dk 0.96  rw 2.61  ext 0.03
      twin/twin        164  dk 1.12  rw 4.90  ext 0.00
      empty/empty       56  dk 2.00  rw 2.00  ext 0.55
      empty/twin        12  dk 1.00  rw 2.50  ext 0.17

  REMOVING a 1 (7577 flips):
  - dk = k(A')-k(A): {-2: 472, -1: 2521, 0: 3173, 1: 996, 2: 284, 3: 118, 4: 10, 5: 3}
  - edit cost (gates of best A' circuit not in A circuit): {0: 95, 1: 377, 2: 2311, 3: 2812, 4: 776, 5: 588, 6: 324, 7: 185, 8: 73, 9: 31, 10: 5}
  - extension: some min circuit of A is contained in some min circuit of A': 39/7577 (1%); new gates then: {2: 37, 3: 2}
  - reverse containment (A' circuit inside A circuit): 95/7577 (1%)
  - core: core(A) and core(A') share a non-output node: 809/7577 (11%); core(A) xor cell meets core(A'): 7577/7577 (100%)
  - smallest rewrite cost (new + deleted nodes + rewired operands): {1: 148, 2: 1827, 3: 1410, 4: 777, 5: 491, 6: 927, 7: 452, 8: 236, 9: 329, 10: 206, 11: 41, 12: 187, 13: 221, 14: 130, 15: 62, 16: 73, 17: 26, 18: 13, 19: 15, 20: 6}; mean 5.25
  - rewrite cost <= 2: 1975/7577 (26%), <= 3: 3385/7577 (45%), >= 5 ("global"): 3415/7577 (45%)
  - path of perturbed nodes (nodes whose table changes exactly at the cell): mean 1.89
  - top rewrite signatures (877 distinct):
        472  O:+-D ; del:A
        461  A:+x*-D ; del:O
        423  A:+y*-D ; del:O
        412  A:+K-D ; del:O
        221  A:+N-D ; del:O ; new:O(x*,x*)
        178  A:+N-D ; del:O ; new:O(K,y*)
        156  A:+N-D ; del:O ; new:O(K,x*)
        137  A:+N-D ; del:O ; new:O(y*,y*)
        136  A:+N-D ; del:O ; new:O(K,x*,y*)
        128  A:+N-D ; O:+Nxu-D ; del:O ; new:O(x*,y*)
  - by change in #distinct rows + #distinct cols (twin classes split/merged): n, mean dk, mean rewrite cost, extension rate
      -2    80  dk -1.35  rw 3.70  ext 0.00
      -1  1063  dk -0.86  rw 4.42  ext 0.00
      +0  4336  dk -0.29  rw 5.45  ext 0.01
      +1  1866  dk 0.27  rw 5.04  ext 0.01
      +2   232  dk 1.12  rw 7.64  ext 0.00
  - by (row type, col type) of the flipped cell in A: n, mean dk, mean rewrite cost, extension rate
      plain/plain     4465  dk -0.68  rw 4.63  ext 0.00
      twin/plain      1420  dk -0.04  rw 4.80  ext 0.00
      plain/full       684  dk 1.16  rw 8.76  ext 0.03
      plain/twin       466  dk 0.03  rw 4.81  ext 0.00
      twin/twin        196  dk 0.86  rw 7.82  ext 0.00
      full/plain       193  dk 1.25  rw 7.87  ext 0.00
      twin/full        102  dk 2.33  rw 6.53  ext 0.14
      full/twin         26  dk 2.46  rw 5.38  ext 0.00
      full/full         25  dk 3.16  rw 9.36  ext 0.12
