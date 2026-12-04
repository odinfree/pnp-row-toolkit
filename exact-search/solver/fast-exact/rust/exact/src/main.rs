// Exact circuit size on the "exactly one x and one y" promise (fast version).
// Truth tables: r*q-bit vectors, bit u*q+v = cell (u,v). x_u = node u (row u),
// y_v = node r+v (column v).  c: AND/OR/NOT, m: AND/OR; fan-in 2, every gate costs 1.
//
// Same normal form and the same pruning rules as ../../six3/package/rust/exact (see the
// comments there and r12/exact/notes.md):
//  (N1) an AND/OR operand that is a gate of the same operation has fan-out >= 2;
//  (N2) every operand of an AND/OR is irredundant (has a private 0/1 cell);
//  (N3) all node tables are distinct, non-constant, and the target appears only at
//       the output, which is the last gate; every gate is read (except the output);
//  (N4) greedy canonical order.
// Component bound and information (separation) bound as before.
//
// Changes for speed (each one keeps every refutation a complete refutation; on the
// benchmarks the search tree is the same node for node except where F6 removes symmetric copies):
//  F1 per-pair node masks; the set-cover checks branch on the pair with the fewest
//     candidates (MRV) and drop a candidate after its branch failed;
//  F2 the unate cover (NOT case) is a DPLL-like search: MRV pair choice (unit pairs
//     first), and a free orientation that failed is flipped for the sibling branches;
//  F3 exact component count for inputs inside the operand enumeration;
//  F4 new slack 0: operands must be pairwise compatible (private pairs survive), see
//     private_cells / compat_graph;
//  F5 (off by default, F5=1) sure-lost private pairs when the new slack is <= 1;
//  F6 symmetry breaking with the grid automorphisms (lex-leader of the gate sequence),
//     see sym_ok;
//  F7 / Q cheap necessary forms of the information check (f7_ok, quick_ok);
//  parallel search: the DFS is cut into prefix jobs on a shared stack; while a thread
//     is idle, busy threads hand over unexplored subtrees (work donation); a found
//     circuit stops all threads.  THREADS=n (default 1).
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAXN: usize = 96;
const W: usize = 6;

#[derive(Clone, Debug)]
struct Gate {
    op: u8, // 0 AND, 1 OR, 2 NOT
    args: Vec<u16>,
}

#[derive(Clone, Default)]
struct Stats {
    info_calls: u64,
    info_cyc: u64,
    ucalls: u64,
    usteps: u64,
    ugive: u64,
    mono_ok: u64,
    fun_fail: u64,
    unate_fail: u64,
    info_pass: u64,
    places: u64,
    comp_fail: u64,
    depth_nodes: Vec<u64>,
    by_s: [[u64; 2]; 8],
    f4_prune: u64,
    f5_prune: u64,
    sym_prune: u64,
    f7_prune: u64,
    q_prune: u64,
    donated: u64,
    f8_prune: u64,
    f9_prune: u64,
    f10_prune: u64,
    pi_prune: u64,
    pn_prune: u64,
    nm_prune: u64,
    pf_prune: u64,
    ro_prune: u64,
    ro_calls: u64,
    ro_skip: u64,
    ro_cyc: u64,
    ro1_calls: u64,
    ro1_prune: u64,
    ro2_calls: u64,
    ro2_prune: u64,
    ro2_core: u64,
    ro2_why: [u64; 5],
    ro1_why: [u64; 2],
    ron_calls: u64,
    ro2n_calls: u64,
    ro3_calls: u64,
    ro3_prune: u64,
    ron_pass: u64,
    ro_cnt: [u64; 4],
    tt_rep: [u64; 2],
    gx_out: [[u64; 6]; 5],
    not_info: [u64; 2],
    f11_prune: [u64; 8],
    f11_nonred: [u64; 8],
    node_slack: [u64; 8],
    leaf_slack: [u64; 8],
    trans_slack: [[u64; 8]; 8],
    cand_slack: [u64; 8],
    xs: [u64; 32],
    rns_cut: u64,
    fo_calls: u64,
    fo_prune: u64,
}

#[derive(Clone)]
struct S {
    n: usize,
    ninp: usize,
    mask: u64,
    target: u64,
    allow_not: bool,
    k: usize,
    nn: usize,
    tab: [u64; MAXN],
    op: [u8; MAXN], // 3 = input
    reads: [u8; MAXN],
    same1: [bool; MAXN],
    gates: Vec<Gate>,
    ux: u32,
    uy: u32,
    allow_x: u32,
    gx: u32,
    allow_y: u32,
    gy: u32,
    nodes: u64,
    pslack: Vec<i32>,
    tt_meas: Option<(std::collections::HashSet<u128>, std::collections::HashSet<u128>)>,
    cmeas: Option<Arc<Mutex<CMeas>>>,
    ro_fast: bool,
    ro_or: Vec<u64>,
    ro_pool: Vec<u64>,
    ro_ents: Vec<RoE>,
    ro_trip: Vec<(usize, u8, u64)>,
    ro_tripk: Vec<u128>,
    rn_pool: Vec<u64>,
    rn_ents: Vec<(usize, [(u32, u32); 8])>,
    rn_keys: Vec<u128>,
    deadline: Instant,
    timed_out: bool,
    sel: Vec<Vec<usize>>,
    dop: Vec<u8>,
    npairs: usize,
    no: usize,
    nq: usize,
    nw: usize,
    dfull: [u64; W],
    up: Vec<[u64; W]>,
    fun: Vec<[u64; W]>,
    dn: Vec<[u64; W]>,
    rin: Vec<[u64; W]>, // pairs (p,q) with p in the node's table
    cin: Vec<[u64; W]>, // pairs (p,q) with q in the node's table
    orin: [Vec<[u64; W]>; 2], // AND: pairs whose one-cell is outside the table; OR: = rin
    ocin: [Vec<[u64; W]>; 2], // AND: pairs whose zero-cell is outside the table; OR: = cin
    gxb: bool,                // GXB: branchless gx_code with orin/ocin (default on)
    ck2: bool,                // CK2: coverk drops a failed first node and filters the second by the last pair
    mnn: usize,     // masks valid for nodes < mnn
    upm: Vec<u128>, // per pair: nodes whose table separates the pair upward
    dnm: Vec<u128>, // per pair: downward
    info_max: i32,
    use_unate: bool,
    ucap: u32,
    use_f4: bool,
    use_f5: bool,
    f5_uf: bool,
    use_f7: bool,
    use_q: bool,
    use_f8: bool,
    use_f9: bool,
    use_f10: bool,
    use_f11: bool,
    umrv: u32,
    f11_max: i32,
    umax_s: i32,
    ubound: bool,
    use_nb: bool,
    use_pn: bool,
    use_dm: bool,
    use_ro: bool,
    order: u8,
    ro_ign: bool,
    use_ro1: bool,
    use_ro2: bool,
    use_ron: bool,
    use_ro2n: bool,
    use_ro3: bool,
    ro3_max: usize,
    don_minslack: i32,
    nr_cap: i32,
    pass_b: bool,
    ro_max: usize,
    use_pf: bool,
    ones_idx: Vec<usize>,
    zeros_idx: Vec<usize>,
    // F6 symmetry breaking: grid automorphisms as cell permutations (identity excluded);
    // stab[d] = automorphisms that fix the tables of gates 0..d-1
    syms: Vec<[u8; 64]>,
    nis: Vec<Option<Box<NI>>>,
    job_limit: u64,
    job_abort: bool,
    share: Option<Arc<Shared>>,
    don_lo: usize,
    don_hi: usize,
    stab: Vec<Vec<u16>>,
    cellpairs: Vec<[u64; W]>,
    // parallel split
    split_depth: usize,
    jobs: Vec<Vec<(u8, Vec<usize>)>>,
    abort: Arc<AtomicBool>,
    stats: Stats,
    prof: bool,
    xst: bool,
    use_rns: bool,     // RNS: exact singleton precheck in RON (round 6)
    use_fo: bool,      // FO: exact (relaxed) test of the slack-1 case um(L) empty: outside read or fan-out (round 6)
    nbx: bool,         // NBX: nb_case tries only nodes that cover the first pair (round 6)
    ro_first: bool,    // ROF: RO family before the information check (round 6)
    fo_min: i32,       // FOMIN: FO only with at least this many components
    mv_on: bool,       // ro_core: add one multi-valued leaf (tables mv_list, separation mv_sep)
    mv_leaf: usize,
    mv_list: Vec<u64>,
    mv_sep: [u64; W],
    ro_ran: bool,      // the last ro_core call ran its DP to the end (ro_pool holds all its tables)
    ro_last_lid: [usize; 32],
    ro_last_m: usize,
    ro_excl: u128,     // nodes left out of L in ro_core (FO: the leaves of a fanned-out gate)
    ro_free: u128,     // nodes whose operation restriction as a leaf is lifted in ro_core (FO)
    use_iv: bool,
    iv_maxm: usize,    // IVMAXM: IV only up to this many leaves (its tables have 2^m entries)      // IV: RO intervals from per-pair separator masks (round 6)
    ivt: [IvTab; 2],   // 0: up-separation, 1: fun-separation
    ocell: [u64; 64],  // one-cell index -> cell bit
    zcell: [u64; 64],  // zero-cell index -> cell bit
}

// per-node data for the subset pruning F4/F5 (computed when slack <= INFOMAX)
type Job = Vec<(u8, Vec<usize>)>;

// shared work queue of the parallel search: (stack of job prefixes, active workers)
struct Shared {
    queue: Mutex<(Vec<Job>, usize)>,
    idle: std::sync::atomic::AtomicUsize,
}

// F11 data for one operand prefix of a gate: cf[k] / cu[k] = pairs that at least k+1
// components outside the absorbed operands separate (fun / up; the top level saturates,
// which can only over-estimate the separated pairs), remf / remu = pairs of uf(I) / um(I)
// that no outside operand separates, pr / pc = AND: pairs whose one-cell / zero-cell is
// outside the gate table so far, OR: inside it.
const GLK: usize = 4;
#[derive(Clone, Copy)]
struct GL {
    cf: [[u64; W]; GLK],
    cu: [[u64; W]; GLK],
    remf: [u64; W],
    remu: [u64; W],
    aabs: u128,
    pr: [u64; W],
    pc: [u64; W],
}

#[derive(Clone)]
struct NI {
    pq: [(u64, u64); MAXN],  // up-private pairs of component a: (P1 cells, Q0 cells)
    ra: [u64; MAXN],         // fun-private pairs of a: cells where a = 1
    ro: [u64; MAXN],         // fun-private pairs of a: cells where a = 0
    privf: [[u64; W]; MAXN], // fun-private pairs of a
    uf: [u64; W],            // pairs no component separates
    outside: u128,           // nodes not in I
    // F4 as a graph: compat[o][a] = nodes b that may share an AND (o=0) / OR (o=1) gate
    // with a when the new slack is 0 (pairwise form of the F4 condition)
    compat: [[u128; MAXN]; 2],
    f10_ready: bool,
    absorbed: [u128; 2],     // nodes that leave I when read by an AND / OR gate
    ufnz: bool,              // uf is not empty
    // F8 (new slack 1): fun-compatibility graph, private up pairs, and for each absorbed
    // component a and key cell c of a private pair the nodes z that could separate the
    // pairs of a lost at c (zc), the nodes covering um(I) (zum0)
    fcompat: [[u128; MAXN]; 2],
    privu: [[u64; W]; MAXN],
    um: [u64; W],
    umnz: bool,
    zum0: u128,
    zc: Vec<u128>,
    f8_ready: bool,
    zcf: Vec<u128>,   // F9: for fun-private pairs of a at key cell c: nodes z separating all of them
    f9_ready: bool,
}

#[derive(Clone, Copy, Default)]
struct RoE {
    sm: usize,
    ta: (u32, u32),
    to: (u32, u32),
    na: (u32, u32),
    no: (u32, u32),
}

// IV (round 6): the RO interval of a leaf set S depends only on the pairs (p, q) whose separating
// leaves all lie in S. Per DP call each pair gets the bit mask mu of the leaves that separate it
// (up- or fun-separation); the pairs are grouped by mu (entries stamped with a generation number, so
// nothing is cleared between calls) and interval(S) = OR of the cell sets of all mu that are subsets
// of S (submask enumeration for small S, else a scan of the distinct masks). Same values as the
// block layout of RF, cheaper per query.
#[derive(Clone, Copy, Default)]
struct IvE {
    g: u32,
    a: u64,
    b: u64,
}

// memo cell; every thread works on its own copy of S, so sharing never happens
#[derive(Clone, Default)]
struct MCell(std::cell::Cell<IvE>);
unsafe impl Sync for MCell {}

#[derive(Clone, Default)]
struct IvTab {
    e: Vec<IvE>,
    memo: Vec<MCell>, // interval per leaf set, valid if stamped with gn
    list: Vec<u16>,
    gn: u32,
}

impl IvTab {
    // tabs: leaf tables; fun: fun-separation instead of up-separation. Returns false if some pair is
    // separated by no leaf at all.
    #[inline(never)]
    fn build(&mut self, tabs: &[u64], target: u64, notf: u64, _ocell: &[u64; 64], _zcell: &[u64; 64], fun: bool) -> bool {
        // profile of a cell = bit mask of the leaves that are 1 on it; the leaves separating the pair
        // (p, q) are prof(p) & !prof(q) (up) or prof(p) ^ prof(q) (fun), so only distinct profiles of
        // one-cells and of zero-cells matter
        let m = tabs.len();
        let mut prof = [0u16; 64];
        for (i, &t) in tabs.iter().enumerate() {
            let mut x = t & (target | notf);
            while x != 0 {
                let c = x.trailing_zeros() as usize;
                x &= x - 1;
                prof[c] |= 1 << i;
            }
        }
        let mut pp = [0u16; 64];
        let mut pc = [0u64; 64];
        let mut np = 0;
        let mut x = target;
        while x != 0 {
            let c = x.trailing_zeros() as usize;
            x &= x - 1;
            let v = prof[c];
            let mut k = 0;
            while k < np && pp[k] != v {
                k += 1;
            }
            if k == np {
                pp[k] = v;
                pc[k] = 0;
                np += 1;
            }
            pc[k] |= 1u64 << c;
        }
        let mut qp = [0u16; 64];
        let mut qc = [0u64; 64];
        let mut nq = 0;
        let mut x = notf;
        while x != 0 {
            let c = x.trailing_zeros() as usize;
            x &= x - 1;
            let v = prof[c];
            let mut k = 0;
            while k < nq && qp[k] != v {
                k += 1;
            }
            if k == nq {
                qp[k] = v;
                qc[k] = 0;
                nq += 1;
            }
            qc[k] |= 1u64 << c;
        }
        if self.e.len() < 1 << m {
            self.e.resize(1 << m, IvE::default());
            self.memo.resize(1 << m, MCell(std::cell::Cell::new(IvE::default())));
        }
        self.gn = self.gn.wrapping_add(1);
        if self.gn == 0 {
            for x in self.e.iter_mut() {
                x.g = 0;
            }
            for x in self.memo.iter() {
                x.0.set(IvE::default());
            }
            self.gn = 1;
        }
        let g = self.gn;
        self.list.clear();
        let e = &mut self.e;
        for a in 0..np {
            let (pv, pcells) = (pp[a], pc[a]);
            for b in 0..nq {
                let mu = if fun { pv ^ qp[b] } else { pv & !qp[b] } as usize;
                let x = unsafe { e.get_unchecked_mut(mu) };
                if x.g != g {
                    x.g = g;
                    x.a = 0;
                    x.b = 0;
                    self.list.push(mu as u16);
                }
                x.a |= pcells;
                x.b |= qc[b];
            }
        }
        e[0].g != g
    }

    // as build (up-separation), but leaf yi is a multi-valued leaf: it counts as separating the pairs
    // in ysep (pair index ip * nq + iq) instead of using tabs[yi]
    #[inline(never)]
    fn build_pairs(&mut self, tabs: &[u64], yi: usize, ysep: &[u64; W], target: u64, notf: u64) -> bool {
        let m = tabs.len();
        let mut prof = [0u16; 64];
        for (i, &t) in tabs.iter().enumerate() {
            if i == yi {
                continue;
            }
            let mut x = t & (target | notf);
            while x != 0 {
                let c = x.trailing_zeros() as usize;
                x &= x - 1;
                prof[c] |= 1 << i;
            }
        }
        if self.e.len() < 1 << m {
            self.e.resize(1 << m, IvE::default());
            self.memo.resize(1 << m, MCell(std::cell::Cell::new(IvE::default())));
        }
        self.gn = self.gn.wrapping_add(1);
        if self.gn == 0 {
            for x in self.e.iter_mut() {
                x.g = 0;
            }
            for x in self.memo.iter() {
                x.0.set(IvE::default());
            }
            self.gn = 1;
        }
        let g = self.gn;
        self.list.clear();
        let e = &mut self.e;
        let nq = notf.count_ones() as usize;
        let mut ip = 0;
        let mut x = target;
        while x != 0 {
            let p = x.trailing_zeros() as usize;
            x &= x - 1;
            let mut iq = 0;
            let mut z = notf;
            while z != 0 {
                let q = z.trailing_zeros() as usize;
                z &= z - 1;
                let pi = ip * nq + iq;
                let mu = ((prof[p] & !prof[q]) as usize) | ((((ysep[pi / 64] >> (pi % 64)) & 1) as usize) << yi);
                let y = unsafe { e.get_unchecked_mut(mu) };
                if y.g != g {
                    y.g = g;
                    y.a = 0;
                    y.b = 0;
                    self.list.push(mu as u16);
                }
                y.a |= 1u64 << p;
                y.b |= 1u64 << q;
                iq += 1;
            }
            ip += 1;
        }
        e[0].g != g
    }

    // (need_in, need_out): cells p / q of the pairs whose separating leaves all lie in sm
    #[inline]
    fn get(&self, sm: usize) -> (u64, u64) {
        let g = self.gn;
        let mm = unsafe { self.memo.get_unchecked(sm) };
        let c = mm.0.get();
        if c.g == g {
            return (c.a, c.b);
        }
        let (a, b) = self.get2(sm);
        mm.0.set(IvE { g, a, b });
        (a, b)
    }

    #[inline]
    fn get2(&self, sm: usize) -> (u64, u64) {
        let (mut a, mut b) = (0u64, 0u64);
        let g = self.gn;
        let k = sm.count_ones();
        if (1usize << k) <= 2 * self.list.len() {
            let mut sub = sm;
            loop {
                let x = unsafe { self.e.get_unchecked(sub) };
                let v = ((x.g == g) as u64).wrapping_neg();
                a |= x.a & v;
                b |= x.b & v;
                if sub == 0 {
                    break;
                }
                sub = (sub - 1) & sm;
            }
        } else {
            for &mu in &self.list {
                if mu as usize & !sm == 0 {
                    let x = &self.e[mu as usize];
                    a |= x.a;
                    b |= x.b;
                }
            }
        }
        (a, b)
    }
}

// CMEAS=1: repeat counts of sub-check inputs (measurement only)
#[derive(Clone, Default)]
struct CMeas {
    sets: Vec<std::collections::HashSet<u128>>,
    tot: Vec<u64>,
    rep: Vec<u64>,
}
impl CMeas {
    fn see(&mut self, i: usize, k: u128) {
        while self.sets.len() <= i { self.sets.push(Default::default()); self.tot.push(0); self.rep.push(0); }
        self.tot[i] += 1;
        if !self.sets[i].insert(k) { self.rep[i] += 1; }
    }
}
fn hmix(h: u128, x: u64) -> u128 {
    let y = (h ^ x as u128).wrapping_mul(0x2545F4914F6CDD1D_9E3779B97F4A7C15u128);
    y ^ (y >> 61)
}

#[inline]
fn rdtsc() -> u64 {
    unsafe { std::arch::x86_64::_rdtsc() }
}

impl S {
    fn set_cover(&mut self, j: usize) {
        let t = self.tab[j];
        let notf = !self.target & self.mask;
        let nq = notf.count_ones() as usize;
        let zero_q = unsafe { std::arch::x86_64::_pext_u64(!t, notf) };
        let one_q = unsafe { std::arch::x86_64::_pext_u64(t, notf) };
        let mut up = [0u64; W];
        let mut fu = [0u64; W];
        let mut ri = [0u64; W];
        let mut ci = [0u64; W];
        let allq = if nq == 64 { !0u64 } else { (1u64 << nq) - 1 };
        let mut fcells = self.target;
        let mut ip = 0usize;
        while fcells != 0 {
            let p = fcells.trailing_zeros();
            fcells &= fcells - 1;
            let off = ip * nq;
            let (wi, bi) = (off / 64, off % 64);
            ci[wi] |= one_q << bi;
            if bi > 0 && bi + nq > 64 {
                ci[wi + 1] |= one_q >> (64 - bi);
            }
            if t >> p & 1 == 1 {
                ri[wi] |= allq << bi;
                if bi > 0 && bi + nq > 64 {
                    ri[wi + 1] |= allq >> (64 - bi);
                }
                up[wi] |= zero_q << bi;
                fu[wi] |= zero_q << bi;
                if bi > 0 && bi + nq > 64 {
                    up[wi + 1] |= zero_q >> (64 - bi);
                    fu[wi + 1] |= zero_q >> (64 - bi);
                }
            } else {
                fu[wi] |= one_q << bi;
                if bi > 0 && bi + nq > 64 {
                    fu[wi + 1] |= one_q >> (64 - bi);
                }
            }
            ip += 1;
        }
        self.up[j] = up;
        self.fun[j] = fu;
        self.rin[j] = ri;
        self.cin[j] = ci;
        let mut nri = [0u64; W];
        let mut nci = [0u64; W];
        for i in 0..W {
            nri[i] = self.dfull[i] & !ri[i];
            nci[i] = self.dfull[i] & !ci[i];
        }
        self.orin[0][j] = nri;
        self.ocin[0][j] = nci;
        self.orin[1][j] = ri;
        self.ocin[1][j] = ci;
        let mut d = [0u64; W];
        for i in 0..W {
            d[i] = fu[i] & !up[i];
        }
        self.dn[j] = d;
    }

    // make the per-pair node masks cover nodes 0..nn
    fn ensure_masks(&mut self) {
        while self.mnn < self.nn {
            let j = self.mnn;
            let bit = 1u128 << j;
            for i in 0..W {
                let mut x = self.up[j][i];
                while x != 0 {
                    let b = x.trailing_zeros() as usize;
                    x &= x - 1;
                    self.upm[i * 64 + b] |= bit;
                }
                let mut x = self.dn[j][i];
                while x != 0 {
                    let b = x.trailing_zeros() as usize;
                    x &= x - 1;
                    self.dnm[i * 64 + b] |= bit;
                }
            }
            self.mnn += 1;
        }
    }

    // node g is removed: drop it from the masks if it is there
    #[inline]
    fn drop_node(&mut self, g: usize) {
        if self.mnn > g {
            debug_assert!(self.mnn == g + 1);
            self.clear_cover(g);
            self.mnn = g;
        }
    }

    fn clear_cover(&mut self, j: usize) {
        let nb = !(1u128 << j);
        for i in 0..W {
            let mut x = self.up[j][i];
            while x != 0 {
                let b = x.trailing_zeros() as usize;
                x &= x - 1;
                self.upm[i * 64 + b] &= nb;
            }
            let mut x = self.dn[j][i];
            while x != 0 {
                let b = x.trailing_zeros() as usize;
                x &= x - 1;
                self.dnm[i * 64 + b] &= nb;
            }
        }
    }

    // DPLL-like unate cover. un: pairs not yet separated; free: nodes of I not yet
    // oriented; budget: extra reads left.  true = a cover may exist (or step cap hit).
    // U1 pre-check of the unate cover from bit planes over the free nodes: pairs no free
    // node covers need paid choices (none with budget 0, one with budget 1, two with
    // budget 2); with budget 0, a free node that is the only cover of one pair upward and
    // of another pair downward cannot take both orientations.
    fn upre(&self, free: u128, budget: i32) -> bool {
        let nw = W;
        let mut c1 = [0u64; W];
        let mut c2 = [0u64; W];
        let mut x = free;
        while x != 0 {
            let w = x.trailing_zeros() as usize;
            x &= x - 1;
            for i in 0..nw {
                let f = self.fun[w][i];
                c2[i] |= c1[i] & f;
                c1[i] |= f;
            }
        }
        let mut z = [0u64; W];
        let mut zn = false;
        for i in 0..nw {
            z[i] = self.dfull[i] & !c1[i];
            zn |= z[i] != 0;
        }
        if zn {
            match budget {
                0 => return false,
                1 => {
                    let mut iu = !0u128;
                    let mut id = !0u128;
                    for i in 0..nw {
                        let mut y = z[i];
                        while y != 0 {
                            let b = y.trailing_zeros() as usize;
                            y &= y - 1;
                            iu &= self.upm[i * 64 + b];
                            id &= self.dnm[i * 64 + b];
                        }
                    }
                    if iu | id == 0 {
                        return false;
                    }
                }
                2 => {
                    if !self.ocover2(&z) {
                        return false;
                    }
                }
                _ => {}
            }
        }
        if budget == 0 {
            let mut x = free;
            while x != 0 {
                let w = x.trailing_zeros() as usize;
                x &= x - 1;
                let mut u = false;
                let mut d = false;
                for i in 0..nw {
                    let e = c1[i] & !c2[i];
                    u |= e & self.up[w][i] != 0;
                    d |= e & self.dn[w][i] != 0;
                }
                if u && d {
                    return false;
                }
            }
        }
        true
    }

    // U2: can the pairs z be covered by at most two (node, orientation) choices?
    fn ocover2(&self, z: &[u64; W]) -> bool {
        let nw = W;
        let mut p0 = usize::MAX;
        for i in 0..nw {
            if z[i] != 0 {
                p0 = i * 64 + z[i].trailing_zeros() as usize;
                break;
            }
        }
        if p0 == usize::MAX {
            return true;
        }
        for orient in 0..2 {
            let mut ws = if orient == 0 { self.upm[p0] } else { self.dnm[p0] };
            while ws != 0 {
                let w = ws.trailing_zeros() as usize;
                ws &= ws - 1;
                let cov = if orient == 0 { &self.up[w] } else { &self.dn[w] };
                let mut iu = !0u128;
                let mut id = !0u128;
                let mut ok = true;
                for i in 0..nw {
                    let mut x = z[i] & !cov[i];
                    while x != 0 {
                        let b = x.trailing_zeros() as usize;
                        x &= x - 1;
                        let p = i * 64 + b;
                        iu &= self.upm[p];
                        id &= self.dnm[p];
                        if iu | id == 0 {
                            ok = false;
                            break;
                        }
                    }
                    if !ok {
                        break;
                    }
                }
                if ok {
                    return true;
                }
            }
        }
        false
    }

    fn ucover(&self, un: &[u64; W], free: u128, budget: i32, steps: &mut u32) -> bool {
        *steps += 1;
        if *steps > self.ucap {
            return true; // give up: no pruning
        }
        let mut best_p = usize::MAX;
        let mut best_c = u32::MAX;
        // U1: with budget 1, the pairs no free node covers need ONE paid node in one orientation
        let ub1 = self.ubound && budget == 1;
        let ub2 = self.ubound && budget == 2;
        let mut iu = !0u128;
        let mut id = !0u128;
        let mut z = [0u64; W];
        'scan: for i in 0..W {
            let mut x = un[i];
            while x != 0 {
                let b = x.trailing_zeros() as usize;
                x &= x - 1;
                let p = i * 64 + b;
                let a = self.upm[p] | self.dnm[p];
                let opts = if budget == 0 { a & free } else { a };
                if opts == 0 {
                    return false;
                }
                if ub1 && a & free == 0 {
                    iu &= self.upm[p];
                    id &= self.dnm[p];
                    if iu | id == 0 {
                        return false;
                    }
                }
                if ub2 && a & free == 0 {
                    z[i] |= 1u64 << b;
                }
                let c = opts.count_ones();
                if c < best_c {
                    best_c = c;
                    best_p = p;
                    if c <= self.umrv {
                        break 'scan;
                    }
                }
            }
        }
        if best_p == usize::MAX {
            return true;
        }
        if ub2 && !self.ocover2(&z) {
            return false;
        }
        let p = best_p;
        let a = self.upm[p] | self.dnm[p];
        let mut fr = a & free;
        let mut un2 = *un;
        let mut free2 = free;
        while fr != 0 {
            let w = fr.trailing_zeros() as usize;
            fr &= fr - 1;
            let bit = 1u128 << w;
            let isup = self.upm[p] & bit != 0;
            let (cov, ocov) = if isup { (&self.up[w], &self.dn[w]) } else { (&self.dn[w], &self.up[w]) };
            let mut nu = un2;
            for i in 0..W {
                nu[i] &= !cov[i];
            }
            if self.ucover(&nu, free2 & !bit, budget, steps) {
                return true;
            }
            // no cover orients w this way: orient it the other way (dominates "unread")
            free2 &= !bit;
            for i in 0..W {
                un2[i] &= !ocov[i];
            }
        }
        if budget > 0 {
            let mut paid = a & !free2;
            while paid != 0 {
                let w = paid.trailing_zeros() as usize;
                paid &= paid - 1;
                let bit = 1u128 << w;
                let isup = self.upm[p] & bit != 0;
                let cov = if isup { &self.up[w] } else { &self.dn[w] };
                let mut nu = un2;
                for i in 0..W {
                    nu[i] &= !cov[i];
                }
                if self.ucover(&nu, free2, budget - 1, steps) {
                    return true;
                }
            }
        }
        false
    }

    // can `un` be covered by at most k nodes of `cand` (up masks, or fun masks if f)?
    fn mcover(&self, un: &[u64; W], mut cand: u128, k: i32, f: bool) -> bool {
        if un[..W].iter().all(|&x| x == 0) {
            return true;
        }
        if k == 0 {
            return false;
        }
        if k == 1 {
            let mut c = cand;
            while c != 0 {
                let w = c.trailing_zeros() as usize;
                c &= c - 1;
                let cov = if f { &self.fun[w] } else { &self.up[w] };
                if (0..W).all(|i| un[i] & !cov[i] == 0) {
                    return true;
                }
            }
            return false;
        }
        let mut best = 0u128;
        let mut best_c = u32::MAX;
        let mut inter = cand;
        for i in 0..W {
            let mut x = un[i];
            while x != 0 {
                let b = x.trailing_zeros() as usize;
                x &= x - 1;
                let p = i * 64 + b;
                let c = (if f { self.upm[p] | self.dnm[p] } else { self.upm[p] }) & cand;
                if c == 0 {
                    return false;
                }
                inter &= c;
                let cc = c.count_ones();
                if cc < best_c {
                    best_c = cc;
                    best = c;
                }
            }
        }
        if k == 1 {
            return inter != 0;
        }
        if inter != 0 {
            return true;
        }
        let mut c = best;
        while c != 0 {
            let w = c.trailing_zeros() as usize;
            c &= c - 1;
            let cov = if f { &self.fun[w] } else { &self.up[w] };
            let mut nu = *un;
            for i in 0..W {
                nu[i] &= !cov[i];
            }
            if self.mcover(&nu, cand, k - 1, f) {
                return true;
            }
            cand &= !(1u128 << w);
        }
        false
    }

    #[inline]
    fn in_info(&self, j: usize) -> bool {
        if j < self.n {
            self.ux >> j & 1 == 1
        } else if j < self.ninp {
            self.uy >> (j - self.n) & 1 == 1
        } else {
            self.reads[j] == 0 || (self.reads[j] == 1 && self.same1[j])
        }
    }

    fn info_ok(&mut self, slack: i32) -> bool {
        if slack > self.info_max {
            return true;
        }
        let c0 = if self.prof { rdtsc() } else { 0 };
        let r = self.info_ok2(slack);
        if self.prof {
            self.stats.info_cyc += rdtsc() - c0;
            self.stats.by_s[slack as usize][r as usize] += 1;
        }
        self.stats.info_calls += 1;
        r
    }

    fn info_ok2(&mut self, slack: i32) -> bool {
        let mut cu = [0u64; W];
        let mut cf = [0u64; W];
        let mut imask = 0u128;
        for j in 0..self.nn {
            if self.in_info(j) {
                imask |= 1u128 << j;
                for i in 0..W {
                    cu[i] |= self.up[j][i];
                    cf[i] |= self.fun[j][i];
                }
            }
        }
        let all = if self.nn >= 128 { !0 } else { (1u128 << self.nn) - 1 };
        let outside = all & !imask;
        let mut um = [0u64; W];
        let mut uf = [0u64; W];
        for i in 0..W {
            um[i] = self.dfull[i] & !cu[i];
            uf[i] = self.dfull[i] & !cf[i];
        }
        // a monotone cover with <= slack nodes is also a functional cover with <= slack nodes
        if slack >= 2 {
            self.ensure_masks();
        }
        if !self.mcover(&uf, outside, slack, true) {
            self.stats.fun_fail += 1;
            return false;
        }
        let fun_ok = self.allow_not && slack >= 1 && self.mcover(&uf, outside, slack - 1, true);
        if self.mcover(&um, outside, slack, false) {
            self.stats.mono_ok += 1;
            return true;
        }
        if !fun_ok {
            self.stats.fun_fail += 1;
            return false;
        }
        if !self.use_unate || slack > self.umax_s {
            return true;
        }
        self.ensure_masks();
        let mut steps = 0u32;
        let r = (!self.ubound || self.upre(imask, slack - 1)) && self.ucover(&self.dfull, imask, slack - 1, &mut steps);
        self.stats.ucalls += 1;
        self.stats.usteps += steps as u64;
        if steps > self.ucap {
            self.stats.ugive += 1;
        }
        if !r {
            self.stats.unate_fail += 1;
        } else {
            self.stats.info_pass += 1;
        }
        r
    }

    #[inline]
    fn needed(&self, ux: u32, uy: u32) -> i32 {
        let cx = ux.count_ones();
        let cy = uy.count_ones();
        let sx = (ux & self.allow_x).count_ones().min(self.gx);
        let sy = (uy & self.allow_y).count_ones().min(self.gy);
        (cx - sx + cy - sy) as i32
    }

    fn comps(&self) -> i32 {
        let mut c = self.needed(self.ux, self.uy);
        for j in self.ninp..self.nn {
            if self.reads[j] == 0 || (self.reads[j] == 1 && self.same1[j]) {
                c += 1;
            }
        }
        c
    }

    #[inline]
    fn reduces(&self, j: usize, o: u8) -> bool {
        if j < self.n {
            self.ux >> j & 1 == 1
        } else if j < self.ninp {
            self.uy >> (j - self.n) & 1 == 1
        } else if self.reads[j] == 0 {
            self.op[j] != o
        } else {
            self.reads[j] == 1 && self.same1[j]
        }
    }

    // apply a gate to the state (no checks); used by place() and by the job replay
    fn apply(&mut self, o: u8, args: &[usize], t: u64) {
        for &a in args {
            if a < self.n {
                self.ux &= !(1 << a);
            } else if a < self.ninp {
                self.uy &= !(1 << (a - self.n));
            } else {
                if self.reads[a] == 0 {
                    self.same1[a] = self.op[a] == o;
                }
                self.reads[a] += 1;
            }
        }
        let g = self.nn;
        self.tab[g] = t;
        self.op[g] = o;
        self.reads[g] = 0;
        self.same1[g] = false;
        self.nn += 1;
    }

    #[inline]
    fn sym_apply(&self, f: usize, t: u64) -> u64 {
        let mu = &self.syms[f];
        let mut x = t;
        let mut out = 0u64;
        while x != 0 {
            let c = x.trailing_zeros() as usize;
            x &= x - 1;
            out |= 1u64 << mu[c];
        }
        out
    }

    // F6: the gate at `depth` must have the smallest table in its orbit under the
    // automorphisms that fix all earlier gate tables (lex-leader of the greedy sequence)
    #[inline]
    fn sym_ok(&self, depth: usize, t: u64) -> bool {
        if depth >= self.stab.len() {
            return true;
        }
        for &f in &self.stab[depth] {
            if self.sym_apply(f as usize, t) < t {
                return false;
            }
        }
        true
    }

    fn sym_push(&mut self, depth: usize, t: u64) {
        if depth >= self.stab.len() || self.stab[depth].is_empty() {
            if depth + 1 < self.stab.len() {
                self.stab[depth + 1].clear();
            }
            return;
        }
        while self.stab.len() <= depth + 1 {
            self.stab.push(Vec::new());
        }
        let mut nx = std::mem::take(&mut self.stab[depth + 1]);
        nx.clear();
        for &f in &self.stab[depth] {
            if self.sym_apply(f as usize, t) == t {
                nx.push(f);
            }
        }
        self.stab[depth + 1] = nx;
    }

    // Q: quick necessary check before the full information check, from the node data:
    // the pairs no new component separates include uf(I) and the fun-private pairs of
    // the absorbed operands that the new gate does not separate.
    fn quick_ok(&self, pq: Option<&NI>, depth: usize, g: usize, sl: i32) -> bool {
        let ni = match pq {
            Some(x) if self.use_q && sl <= 1 => x,
            _ => return true,
        };
        let nw = W;
        let mut u = ni.uf;
        let mut out = ni.outside;
        for &a in &self.sel[depth] {
            if ni.outside >> a & 1 == 0 && !self.in_info(a) {
                out |= 1u128 << a;
                for i in 0..nw {
                    u[i] |= ni.privf[a][i];
                }
            }
        }
        for i in 0..nw {
            u[i] &= !self.fun[g][i];
        }
        self.mcover(&u, out, sl, true)
    }

    fn ro_timed(&mut self) -> bool {
        let c0 = if self.prof { rdtsc() } else { 0 };
        let r = self.ro_ok();
        if self.prof {
            self.stats.ro_cyc += rdtsc() - c0;
        }
        r
    }

    // RO: at slack 0 every remaining gate must lower the component count, so the rest of the
    // circuit is a read-once AND/OR formula whose leaves are the components (see notes, Round 4).
    // Exact test by dynamic programming over leaf subsets, keeping only subformula tables g over a
    // leaf set S that up-separate every pair no leaf outside S up-separates (else f could not be a
    // monotone function of g and the other leaves). Returns true (no prune) when too large.
    fn ro_ok(&mut self) -> bool {
        self.stats.ro_calls += 1;
        self.ro_core(&[], 0, 0)
    }

    // RO1: slack 1, no NOT gate possible (uf(I) not empty, or no NOT gates), and some pair no
    // component up-separates: the one extra read must be a node w outside the components whose
    // up-pairs contain all those pairs (a new gate or a component cannot: it is a monotone function
    // of the components). Then the rest is RO with w as one more leaf.
    fn ro1_timed(&mut self) -> bool {
        let c0 = if self.prof { rdtsc() } else { 0 };
        let r = self.ro1_ok();
        if self.prof {
            self.stats.ro_cnt[3] += rdtsc() - c0;
        }
        r
    }

    fn ro1_ok(&mut self) -> bool {
        self.stats.ro1_calls += 1;
        let nw = W;
        let mut upor = [0u64; W];
        let mut fuor = [0u64; W];
        let mut isleaf = 0u128;
        for j in 0..self.nn {
            if self.in_info(j) {
                isleaf |= 1u128 << j;
                for w in 0..nw {
                    upor[w] |= self.up[j][w];
                    fuor[w] |= self.fun[j][w];
                }
            }
        }
        let mut um = [0u64; W];
        let mut umz = true;
        let mut ufz = true;
        for w in 0..nw {
            um[w] = self.dfull[w] & !upor[w];
            umz &= um[w] == 0;
            ufz &= self.dfull[w] & !fuor[w] == 0;
        }
        if umz || (self.allow_not && ufz && !self.use_ron) {
            self.stats.ro1_why[if umz { 0 } else { 1 }] += 1;
            if umz && self.use_fo && self.use_iv && (!self.allow_not || self.use_ron) && self.comps() >= self.fo_min {
                return self.ro1_umz();
            }
            return true;
        }
        for j in 0..self.nn {
            if isleaf >> j & 1 == 1 {
                continue;
            }
            if (0..nw).all(|w| um[w] & !self.up[j][w] == 0) && self.ro_core(&[j], 0, 0) {
                return true;
            }
        }
        // RON: with uf(L) empty a completion may instead use one absorbing NOT gate
        if self.allow_not && ufz && self.ro_not(&[]) {
            return true;
        }
        // (one more allowed input than the count cannot help: all unread inputs are among the
        // components counted in um, so none of them up-separates a pair of um)
        self.stats.ro1_prune += 1;
        false
    }

    // FO (round 6): slack 1 with um(L) empty (RO1 gave up here: every outside node qualifies). The
    // one event of a completion is one of: (a) a read of an outside node v, (b1) a second read of a
    // component v, (b2) a second read of a new gate g (fan-out), (c) an absorbing NOT, (d) one more
    // optional input read than needed. (a), (b1): read-once monotone over L + v (RO with extra leaf
    // v, for every node v). (b2): g is a subformula over some S of L with >= 2 leaves, so its table
    // passes the RO filter of S (f is monotone in g, which appears twice; the pairs no leaf outside
    // S separates must be separated by g), i.e. it is an AND/OR table of the RO DP over L at S, and
    // the rest is read-once monotone over (L - S) + {g, g}. (c): RON over L. (d): RO with need + 1.
    // true = a completion may exist (no prune).
    fn ro1_umz(&mut self) -> bool {
        self.stats.fo_calls += 1;
        // DP over L (also yields the candidates for g)
        if self.ro_core(&[], 0, 0) || !self.ro_ran {
            return true;
        }
        let m0 = self.ro_last_m;
        let lid0 = self.ro_last_lid;
        let target = self.target;
        let mask = self.mask;
        let mut cand: Vec<(u128, u64)> = Vec::new();
        for e in self.ro_ents.iter() {
            if e.sm.count_ones() < 2 {
                continue;
            }
            let mut nodes = 0u128;
            for i in 0..m0 {
                if e.sm >> i & 1 == 1 {
                    nodes |= 1u128 << lid0[i];
                }
            }
            for r in [e.ta, e.to] {
                for q in r.0..r.1 {
                    let t = self.ro_pool[q as usize];
                    if t == 0 || t == mask || t == target || self.tab[..self.nn].contains(&t) {
                        continue;
                    }
                    cand.push((nodes, t));
                }
            }
        }
        cand.sort_unstable();
        cand.dedup();
        // (a), (b1); for a component the operation restriction of both copies is lifted: a read of a
        // component gate by a gate of the same operation does not reduce (it is the event), and the
        // node then stays a component, so its second read reduces under any gate
        for j in 0..self.nn {
            self.ro_free = 1u128 << j;
            let r = self.ro_core(&[j], 0, 0);
            self.ro_free = 0;
            if r {
                return true;
            }
        }
        if self.allow_not && self.ro_not(&[]) {
            return true;
        }
        if self.ro_core(&[], 1, 0) || self.ro_core(&[], 0, 1) {
            return true;
        }
        let slot = self.nn;
        let old = self.tab[slot];
        let mut r = false;
        for &(nodes, t) in &cand {
            self.tab[slot] = t;
            self.ro_excl = nodes;
            r = self.ro_core(&[slot, slot], 0, 0);
            self.ro_excl = 0;
            if r {
                break;
            }
        }
        self.tab[slot] = old;
        if r {
            return true;
        }
        self.stats.fo_prune += 1;
        false
    }

    // RON (slack 1, a NOT gate is possible, i.e. uf(L) is empty): a completion with the NOT uses the
    // one slack unit on it, so the NOT is absorbing (on a component or a fresh gate) and every other
    // operand reduces: f is a read-once AND/OR formula over exactly L with one NOT gate somewhere.
    // DP over leaf subsets with two layers: NOT-free subformulas (kept if they up- or down-separate
    // every pair no leaf outside S fun-separates: f is monotone or antitone in them, the other leaves
    // enter monotone or antitone) and subformulas containing the NOT (the rest of f is then monotone
    // in them and in all other leaves: the RO interval). true = such a formula may exist (no prune).
    fn ro_not(&mut self, extras: &[usize]) -> bool {
        self.stats.ron_calls += 1;
        let mut lid: [usize; 32] = [0; 32];
        let mut lo: [u8; 32] = [0; 32];
        let mut m = 0usize;
        let mut mand = 0usize;
        let mut optx = 0u32;
        let mut opty = 0u32;
        for j in 0..self.nn {
            let (is_leaf, opc, mandatory, isx) = if j < self.ninp {
                let unread = if j < self.n { self.ux >> j & 1 == 1 } else { self.uy >> (j - self.n) & 1 == 1 };
                let allowed = if j < self.n { self.allow_x >> j & 1 == 1 } else { self.allow_y >> (j - self.n) & 1 == 1 };
                (unread, 2u8, !allowed, j < self.n)
            } else {
                let comp = self.reads[j] == 0 || (self.reads[j] == 1 && self.same1[j]);
                (comp, if self.reads[j] == 0 { self.op[j] } else { 2 }, true, false)
            };
            if !is_leaf {
                continue;
            }
            if m >= self.ro_max {
                self.stats.ro_skip += 1;
                return true;
            }
            lid[m] = j;
            lo[m] = opc;
            if mandatory {
                mand |= 1 << m;
            } else if isx {
                optx |= 1 << m;
            } else {
                opty |= 1 << m;
            }
            m += 1;
        }
        for &extra in extras {
            if m >= self.ro_max {
                self.stats.ro_skip += 1;
                return true;
            }
            lid[m] = extra;
            lo[m] = 2;
            mand |= 1 << m;
            m += 1;
        }
        let sxa = (self.ux & self.allow_x).count_ones();
        let need_ox = sxa - sxa.min(self.gx);
        let sya = (self.uy & self.allow_y).count_ones();
        let need_oy = sya - sya.min(self.gy);
        if need_ox > optx.count_ones() || need_oy > opty.count_ones() {
            return false;
        }
        let full = (1usize << m) - 1;
        let target = self.target;
        let mask = self.mask;
        let notf = mask & !target;
        if self.use_rns {
            // exact precheck: every pair must be fun-separated by some leaf, and every mandatory leaf i
            // must pass its singleton filter: the pairs that only i fun-separates must all be up- or
            // all down-separated by i (else no entry for i exists and no formula contains it)
            let mut c1 = [0u64; W];
            let mut c2 = [0u64; W];
            for i in 0..m {
                let f = &self.fun[lid[i]];
                for w in 0..W {
                    c2[w] |= c1[w] & f[w];
                    c1[w] |= f[w];
                }
            }
            if (0..W).any(|w| self.dfull[w] & !c1[w] != 0) {
                self.stats.rns_cut += 1;
                return false;
            }
            let mut x = mand;
            while x != 0 {
                let i = x.trailing_zeros() as usize;
                x &= x - 1;
                let j = lid[i];
                let mut bu = 0u64;
                let mut bd = 0u64;
                for w in 0..W {
                    let only = self.fun[j][w] & !c2[w];
                    bu |= only & !self.up[j][w];
                    bd |= only & !self.dn[j][w];
                }
                if bu != 0 && bd != 0 {
                    self.stats.rns_cut += 1;
                    return false;
                }
            }
        }
        if self.use_iv && (m <= self.iv_maxm || self.mv_on) {
            let mut tabs = [0u64; 32];
            for i in 0..m {
                tabs[i] = self.tab[lid[i]];
            }
            let mut iu = std::mem::take(&mut self.ivt[0]);
            let mut ifn = std::mem::take(&mut self.ivt[1]);
            iu.build(&tabs[..m], target, notf, &self.ocell, &self.zcell, false);
            let r = if !ifn.build(&tabs[..m], target, notf, &self.ocell, &self.zcell, true) {
                false // a pair that no leaf fun-separates
            } else {
                let (iur, ifr) = (&iu, &ifn);
                let ivl = |sm: usize, fun: bool| -> (u64, u64) { if fun { ifr.get(sm) } else { iur.get(sm) } };
                self.ro_not_dp(m, &lid, &lo, mand, optx, opty, need_ox, need_oy, &ivl)
            };
            self.ivt[0] = iu;
            self.ivt[1] = ifn;
            return r;
        }
        let nqz = (notf.count_ones() as usize).max(1);
        let allp: u64 = { let c = target.count_ones(); if c >= 64 { !0 } else { (1u64 << c) - 1 } };
        // up- and fun-blocks of the pairs, packed as in ro_core (blocks per one-cell or per zero-cell,
        // several blocks per word, SWAR nonzero test), OR-ed over every subset of the low and of the
        // high half of the leaves: tables lo_up, hi_up, lo_fun, hi_fun with stride nb
        let no1 = self.no;
        let nq = self.nq;
        let wds = |blocks: usize, bits: usize| -> usize { let f = (64 / bits.max(1)).max(1); blocks.div_ceil(f) };
        let by_one = wds(no1, nq) <= wds(nq, no1);
        let (nblk, bits) = if by_one { (no1, nq) } else { (nq, no1) };
        let bits = bits.max(1);
        let ff = (64 / bits).max(1);
        let nb = nblk.div_ceil(ff).max(1);
        let bmask: u64 = if bits >= 64 { !0 } else { (1u64 << bits) - 1 };
        let mut wfull = [0u64; 64];
        let mut whigh = [0u64; 64];
        for ib in 0..nblk {
            let (wj, f) = (ib / ff, ib % ff);
            wfull[wj] |= bmask << (f * bits);
            whigh[wj] |= 1u64 << (f * bits + bits - 1);
        }
        let _ = (nqz, allp);
        let h1 = m / 2;
        let nlo = 1usize << h1;
        let nhi = 1usize << (m - h1);
        let mut tb = std::mem::take(&mut self.ro_or);
        let need = 2 * (nlo + nhi + m) * nb;
        if tb.len() < need {
            tb.resize(need, 0);
        }
        {
            let (tabs_part, lb) = tb.split_at_mut(2 * (nlo + nhi) * nb);
            // per leaf: packed up-blocks (lb[i]) and fun-blocks (lb[m + i])
            lb[..2 * m * nb].fill(0);
            for i in 0..m {
                let tt = self.tab[lid[i]];
                let ps = unsafe { std::arch::x86_64::_pext_u64(tt, target) };
                let qz = unsafe { std::arch::x86_64::_pext_u64(!tt, notf) };
                // block ib: up = sel ? val : 0, fun = sel ? val : alt
                let (sel, val, alt) = if by_one {
                    (ps, qz, unsafe { std::arch::x86_64::_pext_u64(tt, notf) })
                } else {
                    (qz, ps, !ps & bmask)
                };
                let (mut wj, mut sh) = (0usize, 0usize);
                for ib in 0..nblk {
                    let on = (sel >> ib & 1).wrapping_neg();
                    lb[i * nb + wj] |= (val & on) << sh;
                    lb[(m + i) * nb + wj] |= ((val & on) | (alt & !on)) << sh;
                    sh += bits;
                    if sh + bits > 64 {
                        sh = 0;
                        wj += 1;
                    }
                }
            }
            let (lou, rest) = tabs_part.split_at_mut(nlo * nb);
            let (hiu, rest) = rest.split_at_mut(nhi * nb);
            let (lof, hif) = rest.split_at_mut(nlo * nb);
            for (tu, tf, base, cnt) in [(lou, lof, 0usize, nlo), (hiu, hif, h1, nhi)] {
                tu[..nb].fill(0);
                tf[..nb].fill(0);
                for t in 1..cnt {
                    let i = base + t.trailing_zeros() as usize;
                    let prev = t & (t - 1);
                    for w in 0..nb {
                        tu[t * nb + w] = tu[prev * nb + w] | lb[i * nb + w];
                        tf[t * nb + w] = tf[prev * nb + w] | lb[(m + i) * nb + w];
                    }
                }
            }
        }
        let lmask = nlo - 1;
        let tbr = &tb;
        // (need_in, need_out) of the pairs that no leaf outside sm up- (fun = false) or fun-separates
        let ivl = |sm: usize, fun: bool| -> (u64, u64) {
            let comp = full & !sm;
            let off = if fun { (nlo + nhi) * nb } else { 0 };
            let a = off + (comp & lmask) * nb;
            let b = off + nlo * nb + (comp >> h1) * nb;
            let mut nzm = 0u64;
            let mut orw = 0u64;
            for w in 0..nb {
                let un = wfull[w] & !(tbr[a + w] | tbr[b + w]);
                orw |= un;
                let lo = wfull[w] & !whigh[w];
                let nzf = (((un & lo).wrapping_add(lo)) | un) & whigh[w];
                nzm |= unsafe { std::arch::x86_64::_pext_u64(nzf, whigh[w]) } << (w * ff);
            }
            let mut fold = 0u64;
            for f in 0..ff {
                fold |= (orw >> (f * bits)) & bmask;
            }
            let (inb, outb) = if by_one { (nzm, fold) } else { (fold, nzm) };
            unsafe { (std::arch::x86_64::_pdep_u64(inb, target), std::arch::x86_64::_pdep_u64(outb, notf)) }
        };
        let r = self.ro_not_dp(m, &lid, &lo, mand, optx, opty, need_ox, need_oy, &ivl);
        self.ro_or = tb;
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn ro_not_dp(&mut self, m: usize, lid: &[usize; 32], lo: &[u8; 32], mand: usize, optx: u32, opty: u32, need_ox: u32, need_oy: u32, ivl: &impl Fn(usize, bool) -> (u64, u64)) -> bool {
        let target = self.target;
        let mask = self.mask;
        let nn = self.nn;
        let tabs = &self.tab[..nn];
        let bad = |t: u64| t == 0 || t == mask || t == target || tabs.contains(&t);
        let rootok = |sm: usize| sm & mand == mand && (sm as u32 & optx).count_ones() == need_ox && (sm as u32 & opty).count_ones() == need_oy;
        // entry: sm and ranges a0, o0, n0a, n0o, a1, o1, n1a, n1o
        let mut pool: Vec<u64> = std::mem::take(&mut self.rn_pool);
        let mut ents: Vec<(usize, [(u32, u32); 8])> = std::mem::take(&mut self.rn_ents);
        let mut keys: Vec<u128> = std::mem::take(&mut self.rn_keys);
        pool.clear();
        ents.clear();
        let r = self.ro_not_dp2(m, lid, lo, mand, optx, opty, need_ox, need_oy, ivl, &mut pool, &mut ents, &mut keys);
        self.rn_pool = pool;
        self.rn_ents = ents;
        self.rn_keys = keys;
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn ro_not_dp2(&mut self, m: usize, lid: &[usize; 32], lo: &[u8; 32], mand: usize, optx: u32, opty: u32, need_ox: u32, need_oy: u32, ivl: &impl Fn(usize, bool) -> (u64, u64), pool: &mut Vec<u64>, ents: &mut Vec<(usize, [(u32, u32); 8])>, keys: &mut Vec<u128>) -> bool {
        let target = self.target;
        let mask = self.mask;
        let nn = self.nn;
        let tabs = &self.tab[..nn];
        let bad = |t: u64| t == 0 || t == mask || t == target || tabs.contains(&t);
        let rootok = |sm: usize| sm & mand == mand && (sm as u32 & optx).count_ones() == need_ox && (sm as u32 & opty).count_ones() == need_oy;
        let mut lstart = [0usize; 34];
        let cap = 1_000_000usize;
        let mut work = 0usize;
        for i in 0..m {
            let sm = 1usize << i;
            let t = self.tab[lid[i]];
            let (fi, fo) = ivl(sm, true);
            let okf = (t & fi == fi && t & fo == 0) || (t & fi == 0 && t & fo == fo);
            let (ui, uo) = ivl(sm, false);
            let mut r = [(0u32, 0u32); 8];
            let p0 = pool.len() as u32;
            if okf && lo[i] != 0 {
                pool.push(t);
            }
            let p1 = pool.len() as u32;
            r[2] = (p0, p1);
            if okf && lo[i] != 1 {
                pool.push(t);
            }
            let p2 = pool.len() as u32;
            r[3] = (p1, p2);
            if okf && self.op[lid[i]] != 2 {
                let ng = !t & mask;
                if ng & ui == ui && ng & uo == 0 {
                    if ng == target && rootok(sm) {
                        self.stats.ron_pass += 1;
                        return true;
                    }
                    if !bad(ng) {
                        pool.push(ng);
                    }
                }
            }
            let p3 = pool.len() as u32;
            r[6] = (p2, p3);
            r[7] = (p2, p3);
            if p3 > p0 {
                ents.push((sm, r));
            }
        }
        lstart[2] = ents.len();
        let xst = self.xst;
        if xst {
            let have = ents[..lstart[2]].iter().fold(0usize, |a, e| a | e.0);
            if have & mand != mand { self.stats.xs[28] += 1; }
        }
        if xst { self.stats.xs[8] += 1; self.stats.xs[9] += m as u64; }
        let rg = |r: (u32, u32)| r.0 as usize..r.1 as usize;
        for k in 2..=m {
            keys.clear();
            for k1 in 1..k {
                let k2 = k - k1;
                if lstart[k2] == lstart[k2 + 1] {
                    continue;
                }
                for i1 in lstart[k1]..lstart[k1 + 1] {
                    let (s1, r1) = ents[i1];
                    let low1 = s1 & s1.wrapping_neg();
                    if xst { self.stats.xs[10] += (lstart[k2 + 1] - lstart[k2]) as u64; }
                    let bad1 = s1 | (low1 - 1);
                    for i2 in lstart[k2]..lstart[k2 + 1] {
                        // disjoint, and the lowest leaf in s1
                        if ents[i2].0 & bad1 != 0 {
                            continue;
                        }
                        let (s2, r2) = ents[i2];
                        if xst { self.stats.xs[11] += 1; if k == 2 { self.stats.xs[14] += 1; } if k == 3 { self.stats.xs[15] += 1; } }
                        let sm = s1 | s2;
                        let key = (sm as u128) << 67;
                        let ne = |r: (u32, u32)| r.1 > r.0;
                        let ya = ne(r2[2]) || ne(r2[0]);
                        let yo = ne(r2[3]) || ne(r2[1]);
                        let need_f = (ne(r1[2]) && ya) || (ne(r1[3]) && yo);
                        let need_u = (ne(r1[6]) && ya) || (ne(r1[2]) && (ne(r2[6]) || ne(r2[4]))) || (ne(r1[7]) && yo) || (ne(r1[3]) && (ne(r2[7]) || ne(r2[5])));
                        let (fi, fo) = if need_f { ivl(sm, true) } else { (0, 0) };
                        let (ui, uo) = if need_u { ivl(sm, false) } else { (0, 0) };
                        // kind 0: AND NOT-free, 1: OR NOT-free, 2: AND with NOT, 3: OR with NOT
                        let mut gen_t = |kind: u128, xr: (u32, u32), yr1: (u32, u32), yr2: (u32, u32), and: bool, keys: &mut Vec<u128>| {
                            for xi in rg(xr) {
                                let x = pool[xi];
                                for yi in rg(yr1).chain(rg(yr2)) {
                                    let t = if and { x & pool[yi] } else { x | pool[yi] };
                                    let ok = if kind < 2 {
                                        (t & fi == fi && t & fo == 0) || (t & fi == 0 && t & fo == fo)
                                    } else {
                                        t & ui == ui && t & uo == 0
                                    };
                                    if ok {
                                        keys.push(key | kind << 64 | t as u128);
                                    }
                                    work += 1;
                                }
                            }
                        };
                        gen_t(0, r1[2], r2[2], r2[0], true, keys);
                        gen_t(1, r1[3], r2[3], r2[1], false, keys);
                        gen_t(2, r1[6], r2[2], r2[0], true, keys);
                        gen_t(2, r1[2], r2[6], r2[4], true, keys);
                        gen_t(3, r1[7], r2[3], r2[1], false, keys);
                        gen_t(3, r1[3], r2[7], r2[5], false, keys);
                        work += 1;
                    }
                }
            }
            if work > cap {
                self.stats.ro_skip += 1;
                return true;
            }
            if xst { self.stats.xs[13] += keys.len() as u64; }
            keys.sort_unstable();
            keys.dedup();
            let mut i = 0;
            while i < keys.len() {
                let sm = (keys[i] >> 67) as usize;
                let mut j = i;
                while j < keys.len() && (keys[j] >> 67) as usize == sm {
                    j += 1;
                }
                let (fi, fo) = ivl(sm, true);
                let (ui, uo) = ivl(sm, false);
                let okf = |t: u64| (t & fi == fi && t & fo == 0) || (t & fi == 0 && t & fo == fo);
                let oku = |t: u64| t & ui == ui && t & uo == 0;
                let root = rootok(sm);
                let mut r = [(0u32, 0u32); 8];
                for kind in 0..4u128 {
                    let a = pool.len() as u32;
                    for q in i..j {
                        if (keys[q] >> 64) & 3 == kind {
                            let t = keys[q] as u64;
                            if (kind < 2 && okf(t)) || (kind >= 2 && oku(t)) {
                                pool.push(t);
                            }
                        }
                    }
                    r[[0usize, 1, 4, 5][kind as usize]] = (a, pool.len() as u32);
                }
                if root && (rg(r[4]).chain(rg(r[5])).any(|q| pool[q] == target)) {
                    self.stats.ron_pass += 1;
                    return true;
                }
                // NOT-free children: OR collections under AND, AND collections under OR
                let a = pool.len() as u32;
                for q in rg(r[1]) {
                    let t = pool[q];
                    if !bad(t) {
                        pool.push(t);
                    }
                }
                r[2] = (a, pool.len() as u32);
                let a = pool.len() as u32;
                for q in rg(r[0]) {
                    let t = pool[q];
                    if !bad(t) {
                        pool.push(t);
                    }
                }
                r[3] = (a, pool.len() as u32);
                // NOT gates over sm (operand: a NOT-free gate)
                let mut negs: [u64; 0] = [];
                let _ = &mut negs;
                let nstart = pool.len();
                for q in rg(r[0]).chain(rg(r[1])) {
                    let t = pool[q];
                    if bad(t) {
                        continue;
                    }
                    let ng = !t & mask;
                    if !oku(ng) {
                        continue;
                    }
                    if ng == target {
                        if root {
                            self.stats.ron_pass += 1;
                            return true;
                        }
                        continue;
                    }
                    if !bad(ng) {
                        pool.push(ng);
                    }
                }
                let nend = pool.len();
                // children with the NOT: OR / AND collections with NOT, and NOT gates
                let a = pool.len() as u32;
                for q in rg(r[5]) {
                    let t = pool[q];
                    if !bad(t) {
                        pool.push(t);
                    }
                }
                for q in nstart..nend {
                    let t = pool[q];
                    pool.push(t);
                }
                r[6] = (a, pool.len() as u32);
                let a = pool.len() as u32;
                for q in rg(r[4]) {
                    let t = pool[q];
                    if !bad(t) {
                        pool.push(t);
                    }
                }
                for q in nstart..nend {
                    let t = pool[q];
                    pool.push(t);
                }
                r[7] = (a, pool.len() as u32);
                if r.iter().any(|x| x.1 > x.0) {
                    ents.push((sm, r));
                }
                i = j;
            }
            lstart[k + 1] = ents.len();
            if xst { self.stats.xs[12] += (lstart[k + 1] - lstart[k]) as u64; }
        }
        false
    }

    // RO2 (new slack 2): L = all components (with all unread inputs), um(L) / uf(L) as in RO1.
    // If um(L) is not empty, no single node outside L up-separates all of um(L), and no NOT gate can
    // be used (no NOT gates, or uf(L) has no fun-cover by one node outside L: a completion with a NOT
    // has one event left, so at most one outside read), then every completion is a monotone formula
    // whose outside leaves up-cover um(L) (new gates are monotone functions of the leaves): it needs
    // two distinct outside reads, which use both slack units, so everything else reduces and the
    // formula is read-once over L + {w1, w2}. Test RO with every such pair (w1, w2).
    // RO3 (new slack 3), same idea as RO2/RO2N one level up. Applies when um(L) has no up-cover by
    // <= 2 outside nodes and (no NOT gates, or uf(L) is not empty and has no fun-cover by one outside
    // node). Then a completion without NOT reads three distinct outside nodes covering um(L) and
    // everything else reduces (RO over L + 3 nodes); a completion with a NOT needs >= 2 outside reads
    // for uf(L) plus the NOT, so it is either an absorbing NOT + reads of w1, w2 (RON over L + w1, w2)
    // or NOT(w1) + a read of w2 (RO over L + NOT(w1) + w2, with um(L) in dn(w1) + up(w2)).
    // More than RO3MAX candidate sets: no decision.
    fn ro3_ok(&mut self) -> bool {
        self.stats.ro3_calls += 1;
        let mut upor = [0u64; W];
        let mut fuor = [0u64; W];
        let mut isleaf = 0u128;
        for j in 0..self.nn {
            if self.in_info(j) {
                isleaf |= 1u128 << j;
                for w in 0..W {
                    upor[w] |= self.up[j][w];
                    fuor[w] |= self.fun[j][w];
                }
            }
        }
        let mut um = [0u64; W];
        let mut uf = [0u64; W];
        let mut umz = true;
        let mut ufz = true;
        for w in 0..W {
            um[w] = self.dfull[w] & !upor[w];
            uf[w] = self.dfull[w] & !fuor[w];
            umz &= um[w] == 0;
            ufz &= uf[w] == 0;
        }
        if umz || (self.allow_not && ufz) || !self.ro_fast {
            return true;
        }
        let all = if self.nn >= 128 { !0u128 } else { (1u128 << self.nn) - 1 };
        let mut ol = [0usize; 128];
        let mut no = 0;
        let mut x = all & !isleaf;
        while x != 0 {
            let j = x.trailing_zeros() as usize;
            x &= x - 1;
            if (0..W).all(|w| um[w] & !self.up[j][w] == 0) {
                return true;
            }
            if self.allow_not && (0..W).all(|w| uf[w] & !self.fun[j][w] == 0) {
                return true;
            }
            ol[no] = j;
            no += 1;
        }
        let cov = |v: &[u64; W], sets: &[&[u64; W]]| (0..W).all(|w| v[w] & !sets.iter().fold(0u64, |a, s| a | s[w]) == 0);
        for i in 0..no {
            for k in i + 1..no {
                if cov(&um, &[&self.up[ol[i]], &self.up[ol[k]]]) {
                    return true; // two outside reads may cover um(L): not decided here
                }
            }
        }
        let cap = self.ro3_max;
        let mut tests = 0usize;
        // monotone: three outside reads
        for i in 0..no {
            for k in i + 1..no {
                for l in k + 1..no {
                    let (a, b, c) = (ol[i], ol[k], ol[l]);
                    if cov(&um, &[&self.up[a], &self.up[b], &self.up[c]]) {
                        tests += 1;
                        if tests > cap || self.ro_core(&[a, b, c], 0, 0) {
                            return true;
                        }
                    }
                }
            }
        }
        if self.allow_not {
            for i in 0..no {
                for k in 0..no {
                    if k == i {
                        continue;
                    }
                    let (a, b) = (ol[i], ol[k]);
                    if !cov(&uf, &[&self.fun[a], &self.fun[b]]) {
                        continue;
                    }
                    // absorbing NOT + reads of a and b (unordered: once)
                    if i < k {
                        tests += 1;
                        if tests > cap || self.ro_not(&[a, b]) {
                            return true;
                        }
                    }
                    // NOT(a) + read of b
                    if self.op[a] != 2 && cov(&um, &[&self.dn[a], &self.up[b]]) {
                        let nt = !self.tab[a] & self.mask;
                        if self.tab[..self.nn].contains(&nt) {
                            continue;
                        }
                        tests += 1;
                        if tests > cap {
                            return true;
                        }
                        let slot = self.nn;
                        let old = self.tab[slot];
                        self.tab[slot] = nt;
                        let r = self.ro_core(&[slot, b], 0, 0);
                        self.tab[slot] = old;
                        if r {
                            return true;
                        }
                    }
                }
            }
        }
        self.stats.ro3_prune += 1;
        false
    }

    fn ro2_ok(&mut self) -> bool {
        self.stats.ro2_calls += 1;
        let mut upor = [0u64; W];
        let mut fuor = [0u64; W];
        let mut isleaf = 0u128;
        for j in 0..self.nn {
            if self.in_info(j) {
                isleaf |= 1u128 << j;
                for w in 0..W {
                    upor[w] |= self.up[j][w];
                    fuor[w] |= self.fun[j][w];
                }
            }
        }
        let mut um = [0u64; W];
        let mut uf = [0u64; W];
        let mut umz = true;
        let mut ufz = true;
        for w in 0..W {
            um[w] = self.dfull[w] & !upor[w];
            uf[w] = self.dfull[w] & !fuor[w];
            umz &= um[w] == 0;
            ufz &= uf[w] == 0;
        }
        if umz || (self.allow_not && ufz) {
            self.stats.ro2_why[if umz { 0 } else { 1 }] += 1;
            return true;
        }
        let all = if self.nn >= 128 { !0u128 } else { (1u128 << self.nn) - 1 };
        let outside = all & !isleaf;
        let mut cl = [0usize; 128];
        let mut nc = 0;
        let mut notw = [0usize; 128];
        let mut nnw = 0;
        let mut x = outside;
        while x != 0 {
            let j = x.trailing_zeros() as usize;
            x &= x - 1;
            if self.allow_not && (0..W).all(|w| uf[w] & !self.fun[j][w] == 0) {
                // a NOT gate plus one outside read (j) may be possible
                notw[nnw] = j;
                nnw += 1;
            }
            let mut hit = false;
            let mut full = true;
            for w in 0..W {
                hit |= um[w] & self.up[j][w] != 0;
                full &= um[w] & !self.up[j][w] == 0;
            }
            if full {
                self.stats.ro2_why[3] += 1;
                return true; // one outside read covers um(L): not decided here
            }
            if hit {
                cl[nc] = j;
                nc += 1;
            }
        }
        if nnw > 0 && !(self.use_ro2n && self.ro_fast) {
            self.stats.ro2_why[2] += 1;
            return true;
        }
        for i1 in 0..nc {
            for i2 in i1 + 1..nc {
                let (a, b) = (cl[i1], cl[i2]);
                if (0..W).all(|w| um[w] & !(self.up[a][w] | self.up[b][w]) == 0) {
                    self.stats.ro2_core += 1;
                    if self.ro_core(&[a, b], 0, 0) {
                        self.stats.ro2_why[4] += 1;
                        return true;
                    }
                }
            }
        }
        // RO2N: completions with a NOT gate (uf(L) is not empty and is fun-covered by the outside
        // node w, which must be read): (B1) an absorbing NOT plus a read of w: read-once over L + w with
        // one NOT (RON with the extra leaf w); (B2) NOT(w) itself (cost 2, nothing else): monotone
        // read-once over L + NOT(w) (RO with an extra leaf of table ~w, which must up-cover um(L)).
        for i in 0..nnw {
            let w = notw[i];
            self.stats.ro2n_calls += 1;
            if self.ro_not(&[w]) {
                self.stats.ro2_why[1] += 1;
                return true;
            }
            if self.op[w] != 2 && (0..W).all(|i| um[i] & !self.dn[w][i] == 0) {
                let nt = !self.tab[w] & self.mask;
                if self.tab[..self.nn].contains(&nt) {
                    continue; // NOT(w) would repeat an existing table
                }
                let slot = self.nn;
                let old = self.tab[slot];
                self.tab[slot] = nt;
                let r = self.ro_core(&[slot], 0, 0);
                self.tab[slot] = old;
                if r {
                    self.stats.ro2_why[1] += 1;
                    return true;
                }
            }
        }
        self.stats.ro2_prune += 1;
        false
    }

    #[inline(never)]
    fn ro_core(&mut self, extras: &[usize], dx: u32, dy: u32) -> bool {
        let nw = W;
        let mut lid: [usize; 32] = [0; 32];
        let mut lo: [u8; 32] = [0; 32];
        let mut m = 0usize;
        let mut mand = 0usize;
        let mut optx = 0u32;
        let mut opty = 0u32;
        let (mut exx, mut exy) = (0u32, 0u32);
        for j in 0..self.nn {
            let (is_leaf, opc, mandatory, isx) = if j < self.ninp {
                let unread = if j < self.n { self.ux >> j & 1 == 1 } else { self.uy >> (j - self.n) & 1 == 1 };
                let allowed = if j < self.n { self.allow_x >> j & 1 == 1 } else { self.allow_y >> (j - self.n) & 1 == 1 };
                (unread, 2u8, !allowed, j < self.n)
            } else {
                let comp = self.reads[j] == 0 || (self.reads[j] == 1 && self.same1[j]);
                (comp, if self.reads[j] == 0 { self.op[j] } else { 2 }, true, false)
            };
            if !is_leaf {
                continue;
            }
            if self.ro_excl >> j & 1 == 1 {
                if !mandatory {
                    if isx { exx += 1 } else { exy += 1 }
                }
                continue;
            }
            if m >= self.ro_max {
                self.stats.ro_skip += 1;
                return true;
            }
            lid[m] = j;
            lo[m] = if self.ro_free >> j & 1 == 1 { 2 } else { opc };
            if mandatory {
                mand |= 1 << m;
            } else if isx {
                optx |= 1 << m;
            } else {
                opty |= 1 << m;
            }
            m += 1;
        }
        for &ex in extras {
            if m >= self.ro_max {
                self.stats.ro_skip += 1;
                return true;
            }
            lid[m] = ex;
            lo[m] = 2;
            mand |= 1 << m;
            m += 1;
        }
        self.ro_ran = false;
        self.ro_last_lid = lid;
        self.ro_last_m = m;
        if self.mv_on {
            if m >= self.ro_max || !self.use_iv || self.mv_list.is_empty() {
                self.stats.ro_skip += 1;
                return true;
            }
            lid[m] = self.nn; // placeholder; the leaf's tables are mv_list
            lo[m] = 2;
            mand |= 1 << m;
            self.mv_leaf = m;
            m += 1;
        }
        let sxa = (self.ux & self.allow_x).count_ones();
        let need_ox = sxa - sxa.min(self.gx) + dx;
        let sya = (self.uy & self.allow_y).count_ones();
        let need_oy = sya - sya.min(self.gy) + dy;
        if exx > need_ox || exy > need_oy {
            return false;
        }
        let (need_ox, need_oy) = (need_ox - exx, need_oy - exy);
        if need_ox > optx.count_ones() || need_oy > opty.count_ones() {
            return false;
        }
        let full = (1usize << m) - 1;
        if let Some(cm) = &self.cmeas {
            let mut v: Vec<(u64, u8, u8)> = (0..m).map(|i| (self.tab[lid[i]], lo[i], if mand >> i & 1 == 1 { 0 } else if optx >> i & 1 == 1 { 1 } else { 2 })).collect();
            v.sort_unstable();
            let mut h = hmix((need_ox as u128) << 8 | need_oy as u128, m as u64);
            for &(t, a, b) in &v { h = hmix(h, t); h = hmix(h, (a as u64) << 8 | b as u64); }
            cm.lock().unwrap().see(2, h);
            let mut tt: Vec<u64> = self.tab[..self.nn].to_vec();
            tt.sort_unstable();
            for &t in &tt { h = hmix(h, t); }
            cm.lock().unwrap().see(3, h);
        }
        let tc0 = if self.prof { rdtsc() } else { 0 };
        let target = self.target;
        let mask = self.mask;
        let notf = mask & !target;
        if self.use_iv && (m <= self.iv_maxm || self.mv_on) {
            let mut tabs = [0u64; 32];
            for i in 0..m {
                tabs[i] = self.tab[lid[i]];
            }
            let mut ivt = std::mem::take(&mut self.ivt[0]);
            let okb = if self.mv_on {
                ivt.build_pairs(&tabs[..m], self.mv_leaf, &self.mv_sep, target, notf)
            } else {
                ivt.build(&tabs[..m], target, notf, &self.ocell, &self.zcell, false)
            };
            let r = if !okb {
                false
            } else {
                let ivr = &ivt;
                let interval = |sm: usize| -> (u64, u64) {
                    let (a, b) = ivr.get(sm);
                    (a, mask & !b)
                };
                self.ro_dp(m, full, &lid, &lo, mand, optx, opty, need_ox, need_oy, tc0, &interval)
            };
            self.ivt[0] = ivt;
            return r;
        }
        let fast = self.ro_fast;
        // interval [lo, hi] for subformulas over S: must up-separate U(S) = pairs no leaf outside S does.
        // RF (default): pairs in a block layout computed from the leaf tables: either one block per
        // one-cell p (bits = zero-cells q with w(p)=1, w(q)=0) or one block per zero-cell q (bits =
        // one-cells), whichever has fewer blocks. U(S) restricted to a block is ~(OR of the blocks of
        // the leaves outside S); need_in / need_out are the nonzero-block map and the OR of the blocks.
        let no1 = self.no;
        let nq = self.nq;
        // packed: F = 64 / bits blocks per word (SWAR nonzero test per field); choose the orientation
        // with fewer words
        let wds = |blocks: usize, bits: usize| -> usize { let f = (64 / bits.max(1)).max(1); blocks.div_ceil(f) };
        let by_one = if fast { wds(no1, nq) <= wds(nq, no1) } else { true }; // blocks indexed by one-cells
        let (nblk, bits) = if by_one { (no1, nq) } else { (nq, no1) };
        let bits = bits.max(1);
        let ff = (64 / bits).max(1); // fields per word
        let nb = if fast { nblk.div_ceil(ff) } else { W };
        let bmask: u64 = if bits >= 64 { !0 } else { (1u64 << bits) - 1 };
        // per word: mask of valid bits, and the high bit of each valid field
        let mut wfull = [0u64; 64];
        let mut whigh = [0u64; 64];
        if fast {
            for ib in 0..nblk {
                let (wj, f) = (ib / ff, ib % ff);
                wfull[wj] |= bmask << (f * bits);
                whigh[wj] |= 1u64 << (f * bits + bits - 1);
            }
        }
        let h1 = m / 2;
        let h2 = m - h1;
        let nlo = 1usize << h1;
        let nhi = 1usize << h2;
        let mut orb = std::mem::take(&mut self.ro_or);
        let need = (nlo + nhi + m) * nb;
        if orb.len() < need {
            orb.resize(need, 0);
        }
        {
            // block representation of the up-pairs of each leaf
            let (tabs_part, lb) = orb.split_at_mut((nlo + nhi) * nb);
            for i in 0..m {
                let out = &mut lb[i * nb..i * nb + nb];
                let t = self.tab[lid[i]];
                if fast {
                    let qs = unsafe { std::arch::x86_64::_pext_u64(!t, notf) };
                    let ps = unsafe { std::arch::x86_64::_pext_u64(t, target) };
                    let (sel, val) = if by_one { (ps, qs) } else { (qs, ps) };
                    out.fill(0);
                    let (mut wj, mut sh) = (0usize, 0usize);
                    for ib in 0..nblk {
                        out[wj] |= ((sel >> ib & 1).wrapping_neg() & val) << sh;
                        sh += bits;
                        if sh + bits > 64 {
                            sh = 0;
                            wj += 1;
                        }
                    }
                } else {
                    out.copy_from_slice(&self.up[lid[i]]);
                }
            }
            let (lo_t, hi_t) = tabs_part.split_at_mut(nlo * nb);
            lo_t[..nb].fill(0);
            for t in 1..nlo {
                let i = t.trailing_zeros() as usize;
                let prev = t & (t - 1);
                for w in 0..nb {
                    lo_t[t * nb + w] = lo_t[prev * nb + w] | lb[i * nb + w];
                }
            }
            hi_t[..nb].fill(0);
            for t in 1..nhi {
                let i = h1 + t.trailing_zeros() as usize;
                let prev = t & (t - 1);
                for w in 0..nb {
                    hi_t[t * nb + w] = hi_t[prev * nb + w] | lb[i * nb + w];
                }
            }
        }
        let allq = if nq >= 64 { !0u64 } else { (1u64 << nq) - 1 };
        let dfull = self.dfull;
        let lmask = nlo - 1;
        let orb_r = &orb;
        let interval = |sm: usize| -> (u64, u64) {
            let comp = full & !sm;
            let a = &orb_r[(comp & lmask) * nb..(comp & lmask) * nb + nb];
            let bh = nlo * nb + (comp >> h1) * nb;
            let b = &orb_r[bh..bh + nb];
            if fast {
                let mut nzm = 0u64;
                let mut orw = 0u64;
                for w in 0..nb {
                    let un = wfull[w] & !(a[w] | b[w]);
                    orw |= un;
                    let lo = wfull[w] & !whigh[w];
                    let nzf = (((un & lo).wrapping_add(lo)) | un) & whigh[w];
                    nzm |= unsafe { std::arch::x86_64::_pext_u64(nzf, whigh[w]) } << (w * ff);
                }
                if orw == 0 {
                    return (0, mask);
                }
                let mut fold = 0u64;
                for f in 0..ff {
                    fold |= (orw >> (f * bits)) & bmask;
                }
                let (inb, outb) = if by_one { (nzm, fold) } else { (fold, nzm) };
                let need_in = unsafe { std::arch::x86_64::_pdep_u64(inb, target) };
                let need_out = unsafe { std::arch::x86_64::_pdep_u64(outb, notf) };
                return (need_in, mask & !need_out);
            }
            let mut un = [0u64; W];
            let mut any = 0u64;
            for w in 0..W {
                un[w] = dfull[w] & !(a[w] | b[w]);
                any |= un[w];
            }
            if any == 0 {
                return (0, mask);
            }
            let mut inb = 0u64;
            let mut fold = 0u64;
            for ip in 0..no1 {
                let off = ip * nq;
                let (w, bi) = (off / 64, off % 64);
                let mut blk = un[w] >> bi;
                if bi > 0 && bi + nq > 64 {
                    blk |= un[w + 1] << (64 - bi);
                }
                blk &= allq;
                fold |= blk;
                inb |= ((blk != 0) as u64) << ip;
            }
            let need_in = unsafe { std::arch::x86_64::_pdep_u64(inb, target) };
            let need_out = unsafe { std::arch::x86_64::_pdep_u64(fold, notf) };
            (need_in, mask & !need_out)
        };
        let r = self.ro_dp(m, full, &lid, &lo, mand, optx, opty, need_ox, need_oy, tc0, &interval);
        drop(interval);
        self.ro_or = orb;
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn ro_dp(&mut self, m: usize, _full: usize, lid: &[usize; 32], lo: &[u8; 32], mand: usize, optx: u32, opty: u32, need_ox: u32, need_oy: u32, tc0: u64, interval: &impl Fn(usize) -> (u64, u64)) -> bool {
        let target = self.target;
        let mask = self.mask;
        let nn = self.nn;
        let tabs = &self.tab[..nn];
        let bad = |t: u64| t == 0 || t == mask || t == target || tabs.contains(&t);
        // entries per live leaf subset: ranges in pool for ta / to (AND / OR collections with >= 2
        // children) and na / no (children allowed under an AND / OR gate)
        let mut pool: Vec<u64> = std::mem::take(&mut self.ro_pool);
        let mut ents: Vec<RoE> = std::mem::take(&mut self.ro_ents);
        let mut trip: Vec<(usize, u8, u64)> = std::mem::take(&mut self.ro_trip);
        pool.clear();
        ents.clear();
        trip.clear();
        let r = self.ro_dp2(m, lid, lo, mand, optx, opty, need_ox, need_oy, tc0, interval, &mut pool, &mut ents, &mut trip);
        self.ro_ran = !r;
        self.ro_pool = pool;
        self.ro_ents = ents;
        self.ro_trip = trip;
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn ro_dp2(&mut self, m: usize, lid: &[usize; 32], lo: &[u8; 32], mand: usize, optx: u32, opty: u32, need_ox: u32, need_oy: u32, tc0: u64, interval: &impl Fn(usize) -> (u64, u64), pool: &mut Vec<u64>, ents: &mut Vec<RoE>, trip: &mut Vec<(usize, u8, u64)>) -> bool {
        let target = self.target;
        let mask = self.mask;
        let nn = self.nn;
        let tabs = &self.tab[..nn];
        let bad = |t: u64| t == 0 || t == mask || t == target || tabs.contains(&t);
        let mut lstart = [0usize; 34];
        let cap = 1_000_000usize;
        let mut work = 0usize;
        lstart[1] = 0;
        for i in 0..m {
            let sm = 1usize << i;
            if self.mv_on && i == self.mv_leaf {
                let (l, h) = interval(sm);
                let p0 = pool.len() as u32;
                for &t in &self.mv_list {
                    if t & l == l && t & !h == 0 && !pool[p0 as usize..].contains(&t) {
                        pool.push(t);
                    }
                }
                let p1 = pool.len() as u32;
                if p1 > p0 {
                    if p1 - p0 == 1 || true {
                        ents.push(RoE { sm, ta: (p0, p0), to: (p1, p1), na: (p0, p1), no: (p0, p1) });
                    }
                }
                continue;
            }
            let t = self.tab[lid[i]];
            let (l, h) = interval(sm);
            if t & l != l || t & !h != 0 {
                continue;
            }
            let p0 = pool.len() as u32;
            pool.push(t);
            let na = if lo[i] != 0 { (p0, p0 + 1) } else { (p0, p0) };
            let no = if lo[i] != 1 { (p0, p0 + 1) } else { (p0, p0) };
            // layout for the RF loops: ta, na adjacent and no, to adjacent
            ents.push(RoE { sm, ta: (p0, p0), to: (no.1, no.1), na, no });
        }
        lstart[2] = ents.len();
        if self.xst {
            let have = ents[..lstart[2]].iter().fold(0usize, |a, e| a | e.sm);
            if have & mand != mand { self.stats.xs[29] += 1; }
        }
        let rng = |pool: &Vec<u64>, r: (u32, u32)| -> std::ops::Range<usize> { let _ = pool; r.0 as usize..r.1 as usize };
        let tc1 = if self.prof { rdtsc() } else { 0 };
        if self.prof { self.stats.ro_cnt[0] += tc1 - tc0; }
        let mut tripk: Vec<u128> = std::mem::take(&mut self.ro_tripk);
        let r = self.ro_levels(m, mand, optx, opty, need_ox, need_oy, interval, pool, ents, trip, &mut tripk, &mut lstart, work, cap);
        self.ro_tripk = tripk;
        r
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn ro_levels(&mut self, m: usize, mand: usize, optx: u32, opty: u32, need_ox: u32, need_oy: u32, interval: &impl Fn(usize) -> (u64, u64), pool: &mut Vec<u64>, ents: &mut Vec<RoE>, trip: &mut Vec<(usize, u8, u64)>, tripk: &mut Vec<u128>, lstart: &mut [usize; 34], mut work: usize, cap: usize) -> bool {
        let target = self.target;
        let mask = self.mask;
        let nn = self.nn;
        let tabs = &self.tab[..nn];
        let bad = |t: u64| t == 0 || t == mask || t == target || tabs.contains(&t);
        let rng = |pool: &Vec<u64>, r: (u32, u32)| -> std::ops::Range<usize> { let _ = pool; r.0 as usize..r.1 as usize };
        let xst = self.xst;
        if xst { self.stats.xs[0] += 1; self.stats.xs[1] += m as u64; self.stats.xs[16 + m.min(15)] += 1; }
        for k in 2..=m {
            let tk = if self.prof { rdtsc() } else { 0 };
            trip.clear();
            tripk.clear();
            for k1 in 1..k {
                let k2 = k - k1;
                if lstart[k2] == lstart[k2 + 1] {
                    continue;
                }
                for i1 in lstart[k1]..lstart[k1 + 1] {
                    let e1 = ents[i1];
                    let low1 = e1.sm & e1.sm.wrapping_neg();
                    if xst { self.stats.xs[2] += (lstart[k2 + 1] - lstart[k2]) as u64; }
                    let bad1 = e1.sm | (low1 - 1);
                    for i2 in lstart[k2]..lstart[k2 + 1] {
                        // disjoint, and the lowest leaf in e1
                        if ents[i2].sm & bad1 != 0 {
                            continue;
                        }
                        let e2 = ents[i2];
                        if xst { self.stats.xs[3] += 1; if k == 2 { self.stats.xs[6] += 1; } if k == 3 { self.stats.xs[7] += 1; } }
                        let sm = e1.sm | e2.sm;
                        if self.ro_fast {
                            // RF: the interval filter is applied when the table is generated
                            let (l, h) = interval(sm);
                            let key = (sm as u128) << 65;
                            // (pool layout: e.ta and e.na adjacent, e.no and e.to adjacent)
                            let ya = &pool[e2.ta.0 as usize..e2.na.1 as usize];
                            let yo = &pool[e2.no.0 as usize..e2.to.1 as usize];
                            for &x in &pool[e1.na.0 as usize..e1.na.1 as usize] {
                                for &y in ya {
                                    let t = x & y;
                                    if t & l == l && t & !h == 0 {
                                        tripk.push(key | t as u128);
                                    }
                                }
                            }
                            for &x in &pool[e1.no.0 as usize..e1.no.1 as usize] {
                                for &y in yo {
                                    let t = x | y;
                                    if t & l == l && t & !h == 0 {
                                        tripk.push(key | 1u128 << 64 | t as u128);
                                    }
                                }
                            }
                            work += 1 + (e1.na.1 - e1.na.0) as usize * ya.len() + (e1.no.1 - e1.no.0) as usize * yo.len();
                            if xst { self.stats.xs[30] += ((e1.na.1 - e1.na.0) * (e2.na.1 - e2.na.0 + e2.ta.1 - e2.ta.0) + (e1.no.1 - e1.no.0) * (e2.no.1 - e2.no.0 + e2.to.1 - e2.to.0)) as u64; self.stats.xs[31] += 1; }
                            continue;
                        }
                        for xi in rng(&pool, e1.na) {
                            let x = pool[xi];
                            for yi in rng(&pool, e2.na).chain(rng(&pool, e2.ta)) {
                                trip.push((sm, 0, x & pool[yi]));
                            }
                        }
                        for xi in rng(&pool, e1.no) {
                            let x = pool[xi];
                            for yi in rng(&pool, e2.no).chain(rng(&pool, e2.to)) {
                                trip.push((sm, 1, x | pool[yi]));
                            }
                        }
                        work += 1;
                    }
                }
            }
            work += trip.len();
            if xst { self.stats.xs[5] += tripk.len() as u64; }
            if work > cap {
                self.stats.ro_skip += 1;
                return true;
            }
            let tk2 = if self.prof { rdtsc() } else { 0 };
            if self.prof { self.stats.ro_cnt[1] += tk2 - tk; }
            if self.ro_fast {
                tripk.sort_unstable();
                tripk.dedup();
                let mut i = 0;
                while i < tripk.len() {
                    let sm = (tripk[i] >> 65) as usize;
                    let mut j = i;
                    while j < tripk.len() && (tripk[j] >> 65) as usize == sm {
                        j += 1;
                    }
                    // AND tables (op 0) come first in the sorted run, then OR tables. Pool layout:
                    // ta (AND tables), na (OR tables allowed under AND), no (AND tables allowed under
                    // OR), to (OR tables)
                    let a0 = pool.len() as u32;
                    let mut q = i;
                    while q < j && (tripk[q] >> 64) & 1 == 0 {
                        pool.push(tripk[q] as u64);
                        q += 1;
                    }
                    let a1 = pool.len() as u32;
                    let qo = q;
                    while q < j {
                        let t = tripk[q] as u64;
                        if !bad(t) {
                            pool.push(t);
                        }
                        q += 1;
                    }
                    let n1 = pool.len() as u32;
                    for q in a0..a1 {
                        let t = pool[q as usize];
                        if !bad(t) {
                            pool.push(t);
                        }
                    }
                    let q1 = pool.len() as u32;
                    for q in qo..j {
                        pool.push(tripk[q] as u64);
                    }
                    let o2 = pool.len() as u32;
                    if a1 > a0 || o2 > q1 {
                        if sm & mand == mand
                            && (sm as u32 & optx).count_ones() == need_ox
                            && (sm as u32 & opty).count_ones() == need_oy
                            && (pool[a0 as usize..a1 as usize].contains(&target) || pool[q1 as usize..o2 as usize].contains(&target))
                        {
                            return true;
                        }
                        ents.push(RoE { sm, ta: (a0, a1), to: (q1, o2), na: (a1, n1), no: (n1, q1) });
                    }
                    i = j;
                }
                lstart[k + 1] = ents.len();
                if xst { self.stats.xs[4] += (lstart[k + 1] - lstart[k]) as u64; }
                continue;
            }
            trip.sort_unstable();
            trip.dedup();
            let mut i = 0;
            while i < trip.len() {
                let sm = trip[i].0;
                let mut j = i;
                while j < trip.len() && trip[j].0 == sm {
                    j += 1;
                }
                let (l, h) = interval(sm);
                let ok = |t: u64| t & l == l && t & !h == 0;
                let a0 = pool.len() as u32;
                for q in i..j {
                    if trip[q].1 == 0 && ok(trip[q].2) {
                        pool.push(trip[q].2);
                    }
                }
                let a1 = pool.len() as u32;
                for q in i..j {
                    if trip[q].1 == 1 && ok(trip[q].2) {
                        pool.push(trip[q].2);
                    }
                }
                let o1 = pool.len() as u32;
                for q in a1..o1 {
                    let t = pool[q as usize];
                    if !bad(t) {
                        pool.push(t);
                    }
                }
                let n1 = pool.len() as u32;
                for q in a0..a1 {
                    let t = pool[q as usize];
                    if !bad(t) {
                        pool.push(t);
                    }
                }
                let q1 = pool.len() as u32;
                if a0 < o1 {
                    if sm & mand == mand
                        && (sm as u32 & optx).count_ones() == need_ox
                        && (sm as u32 & opty).count_ones() == need_oy
                        && pool[a0 as usize..o1 as usize].contains(&target)
                    {
                        return true;
                    }
                    ents.push(RoE { sm, ta: (a0, a1), to: (a1, o1), na: (o1, n1), no: (n1, q1) });
                }
                i = j;
            }
            lstart[k + 1] = ents.len();
            if self.prof { self.stats.ro_cnt[2] += rdtsc() - tk2; }
        }
        false
    }

    // state key (measurement): gate tables with op, status and M_j (largest table of a later gate),
    // plus the unread inputs and the gates used; second key without M_j
    fn state_keys(&self, used: usize) -> (u128, u128) {
        let mut v: Vec<(u64, u8, u8, u64)> = Vec::with_capacity(self.nn);
        let mut mx = 0u64;
        let mut ms = vec![0u64; self.nn];
        for j in (self.ninp..self.nn).rev() {
            ms[j] = mx;
            mx = mx.max(self.tab[j] + 1);
        }
        for j in self.ninp..self.nn {
            let st = if self.reads[j] == 0 { 0 } else if self.reads[j] == 1 && self.same1[j] { 1 } else { 2 };
            v.push((self.tab[j], self.op[j], st, ms[j]));
        }
        v.sort_unstable();
        let mut h1: u128 = 0x9e3779b97f4a7c15f39cc0605cedc834 ^ ((self.ux as u128) << 64 | (self.uy as u128) << 32 | used as u128);
        let mut h2: u128 = 0x1234567 ^ used as u128;
        let mix = |h: u128, x: u64| -> u128 {
            let y = (h ^ x as u128).wrapping_mul(0x2545F4914F6CDD1D_9E3779B97F4A7C15u128);
            y ^ (y >> 61)
        };
        for &(t, o, st, m) in &v {
            h1 = mix(h1, t);
            h1 = mix(h1, (o as u64) << 8 | st as u64);
            h2 = mix(h2, t);
            let _ = (o, st);
            h1 = mix(h1, m);
        }
        (h1, h2)
    }

    fn place(&mut self, depth: usize, used: usize, o: u8, t: u64, w: usize, pq: Option<&NI>) -> bool {
        let r = self.k - used;
        let r2 = r - w;
        if r2 == 0 {
            if t != self.target {
                return false;
            }
        } else if t == self.target {
            return false;
        }
        if t == 0 || t == self.mask {
            return false;
        }
        let maxop = *self.sel[depth].last().unwrap();
        for j in (maxop + 1).max(self.ninp)..self.nn {
            if self.tab[j] > t {
                return false;
            }
        }
        for j in 0..self.nn {
            if self.tab[j] == t {
                return false;
            }
        }
        if !self.sym_ok(depth, t) {
            self.stats.sym_prune += 1;
            return false;
        }
        self.stats.places += 1;
        let mut argbuf = [0usize; 40];
        let na = self.sel[depth].len();
        argbuf[..na].copy_from_slice(&self.sel[depth]);
        let args = &argbuf[..na];
        let (oux, ouy) = (self.ux, self.uy);
        let mut saved: [(u8, bool); 40] = [(0, false); 40];
        for (q, &a) in args.iter().enumerate() {
            if a >= self.ninp {
                saved[q] = (self.reads[a], self.same1[a]);
            }
        }
        self.apply(o, args, t);
        let g = self.nn - 1;
        self.dop[depth] = o;
        let comps = self.comps();
        let mut ok = false;
        let mut covered = false;
        let mut ro_pass = false;
        if comps <= (r2 + 1) as i32
            && (r2 == 0 || {
                self.set_cover(g);
                covered = true;
                let sl = r2 as i32 + 1 - comps;
                // ROF (round 6): the RO family (exact completion tests) before the information
                // check; both are necessary conditions, so the order changes only the cost
                (!self.ro_first || sl > 3 || {
                    ro_pass = self.ro_family(comps, r2 as i32);
                    ro_pass
                }) && (sl > self.info_max || {
                    let q = self.quick_ok(pq, depth, g, sl);
                    if !q {
                        self.stats.q_prune += 1;
                    }
                    q
                }) && {
                    let r = self.info_ok(sl);
                    if o == 2 {
                        self.stats.not_info[r as usize] += 1;
                    }
                    r
                }
            })
        {
            if r2 == 0 {
                ok = comps == 1;
            } else if ro_pass {
                self.sym_push(depth, t);
                ok = self.dfs(depth + 1, used + w);
            } else if self.use_ro && comps == (r2 + 1) as i32 && !self.ro_timed() && !self.ro_ign {
                self.stats.ro_prune += 1;
            } else if self.use_ro1 && comps == r2 as i32 && !self.ro1_timed() && !self.ro_ign {
            } else if self.use_ro2 && comps + 1 == r2 as i32 && !self.ro2_ok() && !self.ro_ign {
            } else if self.use_ro3 && comps + 2 == r2 as i32 && !self.ro3_ok() && !self.ro_ign {
            } else {
                self.sym_push(depth, t);
                ok = self.dfs(depth + 1, used + w);
            }
        } else if comps > (r2 + 1) as i32 {
            self.stats.comp_fail += 1;
        }
        if ok {
            self.gates.push(Gate { op: o, args: args.iter().map(|&a| a as u16).collect() });
            return true;
        }
        if covered {
            self.drop_node(g);
        }
        self.nn -= 1;
        for (q, &a) in args.iter().enumerate() {
            if a >= self.ninp {
                self.reads[a] = saved[q].0;
                self.same1[a] = saved[q].1;
            }
        }
        self.ux = oux;
        self.uy = ouy;
        false
    }

    // the RO family at new slack r2 + 1 - comps (0 to 3); false = prune
    fn ro_family(&mut self, comps: i32, r2: i32) -> bool {
        if self.use_ro && comps == r2 + 1 {
            if !self.ro_timed() && !self.ro_ign {
                self.stats.ro_prune += 1;
                return false;
            }
            return true;
        }
        if self.use_ro1 && comps == r2 {
            return self.ro1_timed() || self.ro_ign;
        }
        if self.use_ro2 && comps + 1 == r2 {
            return self.ro2_ok() || self.ro_ign;
        }
        if self.use_ro3 && comps + 2 == r2 {
            return self.ro3_ok() || self.ro_ign;
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn subsets(&mut self, depth: usize, used: usize, o: u8, start: usize, part: u64, nonred: i32, slack: i32, rmax: usize, pq: Option<&NI>, req: u64, sux: u32, suy: u32, cm: u128, fm: u128, pwu: bool, pwf: bool, gl: Option<&GL>, dead: u128) -> bool {
        let cnt = self.sel[depth].len();
        if cnt >= 2 {
            let mut ok = true;
            {
                let s = &self.sel[depth];
                for q in 0..cnt {
                    let mut others = if o == 0 { self.mask } else { 0 };
                    for (p, &a) in s.iter().enumerate() {
                        if p != q {
                            if o == 0 {
                                others &= self.tab[a];
                            } else {
                                others |= self.tab[a];
                            }
                        }
                    }
                    if others == part {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && !(self.pass_b && nonred == 0) && self.place(depth, used, o, part, cnt - 1, pq) {
                return true;
            }
            if self.timed_out {
                return false;
            }
        }
        if cnt >= rmax + 1 {
            return false;
        }
        let all = if self.nn >= 128 { !0u128 } else { (1u128 << self.nn) - 1 };
        let mut cands = all & !((1u128 << start) - 1) & !dead;
        if let Some(ni) = pq {
            if nonred == slack {
                // only reducing operands that are compatible with all chosen ones
                cands &= cm & ni.absorbed[o as usize];
            } else if nonred + 1 == slack {
                if let Some(g) = gl {
                    // F11 for operands that do not reduce (new slack 0), as a node mask
                    let m = ni.absorbed[o as usize] | self.gx_nonred_mask(g, o, ni);
                    cands &= m;
                }
            }
        }
        // DM pass 1: candidates that fail F11 (or the slack) fail with every superset of
        // operands, so they are also removed from all deeper levels below this prefix
        let mut ndead = dead;
        let mut checked = 0u128;
        if self.use_dm {
            if let (Some(ni), Some(g)) = (pq, gl) {
                // PF: prefix-level part of F11 for operands that are not absorbed: their Uf, Uu
                // contain A0, B0 below and their cover candidates are O + absorbed operands
                let ab = ni.absorbed[o as usize];
                let mut pf = [true; 8];
                if self.use_pf && cands & !ab != 0 {
                    let nw = W;
                    let mut a0 = [0u64; W];
                    let mut b0 = [0u64; W];
                    for i in 0..nw {
                        a0[i] = self.dfull[i] & !g.cf[0][i] & g.pr[i] & g.pc[i];
                        let side = if o == 0 { g.pr[i] } else { g.pc[i] };
                        b0[i] = self.dfull[i] & !g.cu[0][i] & side;
                    }
                    let cand = ni.outside | g.aabs;
                    for sn in [slack - nonred, slack - nonred - 1] {
                        if sn < 0 || sn > self.f11_max {
                            continue;
                        }
                        let k = sn as usize;
                        pf[k] = self.coverk(&a0, cand, k, true)
                            && (self.coverk(&b0, cand, k, false) || (self.allow_not && k >= 1 && self.coverk(&a0, cand, k - 1, true)));
                    }
                }
                let mut c1 = cands;
                while c1 != 0 {
                    let a = c1.trailing_zeros() as usize;
                    c1 &= c1 - 1;
                    let bit = 1u128 << a;
                    let ta = self.tab[a];
                    let np = if o == 0 { part & ta } else { part | ta };
                    let red = if a < self.n {
                        sux >> a & 1 == 1 && self.needed(sux & !(1u32 << a), suy) < self.needed(sux, suy)
                    } else if a < self.ninp {
                        suy >> (a - self.n) & 1 == 1 && self.needed(sux, suy & !(1u32 << (a - self.n))) < self.needed(sux, suy)
                    } else {
                        self.reduces(a, o)
                    };
                    let nr = nonred + if red { 0 } else { 1 };
                    if nr > slack || nr > self.nr_cap {
                        ndead |= bit;
                        cands &= !bit;
                        continue;
                    }
                    let _ = np;
                    if nr + self.f11_max >= slack {
                        let sn = (slack - nr) as usize;
                        if !pf[sn] && ab & bit == 0 {
                            // a is not absorbed: its Uf, Uu contain A0, B0 and its cover
                            // candidates are those of the prefix
                            self.stats.pf_prune += 1;
                            ndead |= bit;
                            cands &= !bit;
                            continue;
                        }
                        let code = self.gx_code(g, o, a, ni, sn);
                        if self.prof {
                            self.stats.gx_out[sn.min(4)][code as usize] += 1;
                        }
                        if code == 0 || code == 2 || code == 3 {
                            self.stats.f11_prune[sn] += 1;
                            ndead |= bit;
                            cands &= !bit;
                            continue;
                        }
                        checked |= bit;
                    }
                }
            }
        }
        while cands != 0 {
            let a = cands.trailing_zeros() as usize;
            cands &= cands - 1;
            if self.prof {
                self.stats.cand_slack[(slack as usize).min(7)] += 1;
            }
            let ta = self.tab[a];
            let np;
            if o == 0 {
                if cnt > 0 && ta & part == part {
                    continue;
                }
                np = part & ta;
                if np == 0 {
                    continue;
                }
            } else {
                if cnt > 0 && ta | part == part {
                    continue;
                }
                np = part | ta;
                if np == self.mask {
                    continue;
                }
            }
            // red: reading a lowers comps (exact, also for inputs: the count of
            // inputs still to be read is evaluated after the earlier operands);
            // absorbed: a leaves the component set I
            let (mut nux, mut nuy) = (sux, suy);
            let (red, absorbed) = if a < self.n {
                let ab = sux >> a & 1 == 1;
                nux &= !(1u32 << a);
                (ab && self.needed(nux, suy) < self.needed(sux, suy), ab)
            } else if a < self.ninp {
                let ab = suy >> (a - self.n) & 1 == 1;
                nuy &= !(1u32 << (a - self.n));
                (ab && self.needed(sux, nuy) < self.needed(sux, suy), ab)
            } else {
                let r = self.reduces(a, o);
                (r, r)
            };
            let nr = nonred + if red { 0 } else { 1 };
            if nr > slack || nr > self.nr_cap {
                continue;
            }
            // F4: if the new slack will be 0, the rest of the circuit is a monotone
            // read-once formula of the components, so the gate must keep every pair
            // that only an absorbed operand separates upward (see private_cells)
            let mut nreq = req;
            let mut ncm = cm;
            let mut nfm = fm;
            let npwu = pwu && (cm >> a & 1 == 1);
            let npwf = pwf && (fm >> a & 1 == 1);
            if let Some(ni) = pq {
                ncm &= ni.compat[o as usize][a];
                nfm &= ni.fcompat[o as usize][a];
                if absorbed {
                    nreq |= if o == 0 { ni.pq[a].0 } else { ni.pq[a].1 };
                }
                if nr + self.f11_max >= slack && gl.is_some() && checked >> a & 1 == 0 {
                    let sn = (slack - nr) as usize;
                    let code = self.gx_code(gl.unwrap(), o, a, ni, sn);
                    if self.prof {
                        self.stats.gx_out[sn.min(4)][code as usize] += 1;
                    }
                    if code == 0 || code == 2 || code == 3 {
                        self.stats.f11_prune[sn] += 1;
                        if !red {
                            self.stats.f11_nonred[sn] += 1;
                        }
                        continue;
                    }
                }
                if nr == slack && (if o == 0 { nreq & !np } else { nreq & np }) != 0 {
                    self.stats.f4_prune += 1;
                    continue;
                }
                // F7: pairs that no component separates can only be separated by the
                // gate through operands outside I; with new slack <= 1 the rest must be
                // separated by one more node outside I (slack 1) or not at all (slack 0)
                if nr + 1 == slack && ni.f10_ready {
                    if !self.s1_ok(depth, o, np, a, ni) {
                        self.stats.f10_prune += 1;
                        continue;
                    }
                } else if nr + 1 >= slack && ni.ufnz && self.use_f7 && !self.f7_ok(depth, a, nr == slack, ni) {
                    self.stats.f7_prune += 1;
                    continue;
                }
                if nr + 1 == slack && !npwu && ni.f8_ready && !ni.f10_ready && !self.f8_ok(depth, o, np, a, npwf, ni) {
                    self.stats.f8_prune += 1;
                    continue;
                }
                if nr + 2 == slack && !npwu && ni.f9_ready && !self.f9_ok(depth, o, np, a, npwf, ni) {
                    self.stats.f9_prune += 1;
                    continue;
                }
                if nr + 1 >= slack && self.use_f5 && !self.f5_ok(depth, o, np, a, ni) {
                    self.stats.f5_prune += 1;
                    continue;
                }
            }
            self.sel[depth].push(a);
            let ngl = match (gl, pq) {
                (Some(g), Some(ni)) => Some(self.gx_child(g, o, a, ni)),
                _ => None,
            };
            let f = self.subsets(depth, used, o, a + 1, np, nr, slack, rmax, pq, nreq, nux, nuy, ncm, nfm, npwu, npwf, ngl.as_ref(), ndead);
            self.sel[depth].pop();
            if f {
                return true;
            }
        }
        false
    }

    // for each component a (node of I): P1 = cells p and Q0 = cells q of the pairs (p,q)
    // that a separates upward and no other component does.  With slack 0 the rest of
    // the circuit is a monotone read-once formula of the components, so a gate that
    // absorbs a must separate these pairs: AND needs P1(a) inside its table, OR needs
    // Q0(a) outside it.
    fn private_cells(&self, ni: &mut NI) {
        let nw = W;
        let mut c1 = [0u64; W];
        let mut c2 = [0u64; W];
        let mut f1 = [0u64; W];
        let mut f2 = [0u64; W];
        let mut outside = 0u128;
        for j in 0..self.nn {
            if self.in_info(j) {
                for i in 0..nw {
                    c2[i] |= c1[i] & self.up[j][i];
                    c1[i] |= self.up[j][i];
                    f2[i] |= f1[i] & self.fun[j][i];
                    f1[i] |= self.fun[j][i];
                }
            } else {
                outside |= 1u128 << j;
            }
        }
        ni.outside = outside;
        for i in 0..nw {
            ni.uf[i] = self.dfull[i] & !f1[i];
        }
        ni.ufnz = ni.uf[..nw].iter().any(|&x| x != 0);
        for i in 0..nw {
            ni.um[i] = self.dfull[i] & !c1[i];
        }
        ni.umnz = ni.um[..nw].iter().any(|&x| x != 0);
        let notf = !self.target & self.mask;
        let nq = notf.count_ones() as usize;
        let qm = if nq == 64 { !0u64 } else { (1u64 << nq) - 1 };
        for j in 0..self.nn {
            if !self.in_info(j) {
                continue;
            }
            let mut pr = [0u64; W];
            let mut pf = [0u64; W];
            for i in 0..nw {
                pr[i] = self.up[j][i] & !c2[i];
                if self.use_f5 || self.use_q || self.use_f8 || self.use_f9 || self.use_f10 {
                    pf[i] = self.fun[j][i] & !f2[i];
                }
            }
            ni.privf[j] = pf;
            ni.privu[j] = pr;
            let mut p1 = 0u64;
            let mut qs = 0u64;
            let mut pc = 0u64; // one-cells in fun-private pairs
            let mut qf = 0u64; // zero-cells (as q index) in fun-private pairs
            let mut fc = self.target;
            let mut ip = 0usize;
            while fc != 0 {
                let p = fc.trailing_zeros();
                fc &= fc - 1;
                let off = ip * nq;
                let (wi, bi) = (off / 64, off % 64);
                let mut sl = pr[wi] >> bi;
                let mut sf = pf[wi] >> bi;
                if bi > 0 && bi + nq > 64 {
                    sl |= pr[wi + 1] << (64 - bi);
                    sf |= pf[wi + 1] << (64 - bi);
                }
                sl &= qm;
                sf &= qm;
                if sl != 0 {
                    p1 |= 1u64 << p;
                    qs |= sl;
                }
                if sf != 0 {
                    pc |= 1u64 << p;
                    qf |= sf;
                }
                ip += 1;
            }
            let q0 = unsafe { std::arch::x86_64::_pdep_u64(qs, notf) };
            ni.pq[j] = (p1, q0);
            let cells = pc | unsafe { std::arch::x86_64::_pdep_u64(qf, notf) };
            let t = self.tab[j];
            ni.ra[j] = cells & t;
            ni.ro[j] = cells & !t;
        }
    }

    // F5: if the new slack will be <= 1, the pairs that no new component separates
    // (pairs that no component separates now and the gate surely does not separate,
    // plus fun-private pairs of absorbed operands that the gate surely loses) must all be separated by ONE node outside the
    // new component set; operands added later cannot help (they are components, which
    // separate none of these pairs).
    fn f5_ok(&self, depth: usize, o: u8, part: u64, a_new: usize, ni: &NI) -> bool {
        let nw = W;
        // pairs no component separates: lost for sure only if the gate cannot separate
        // them either (AND: both cells outside part; OR: both cells inside part)
        let mut lost = [0u64; W];
        if self.f5_uf && ni.uf[..nw].iter().any(|&x| x != 0) {
            let mut touch = [0u64; W];
            let mut cs = if o == 0 { part } else { !part & self.mask };
            while cs != 0 {
                let c = cs.trailing_zeros() as usize;
                cs &= cs - 1;
                for i in 0..nw {
                    touch[i] |= self.cellpairs[c][i];
                }
            }
            for i in 0..nw {
                lost[i] = ni.uf[i] & !touch[i];
            }
        }
        let mut absorbed = 0u128;
        let sel = &self.sel[depth];
        for idx in 0..=sel.len() {
            let a = if idx < sel.len() { sel[idx] } else { a_new };
            let ab = if a < self.n {
                self.ux >> a & 1 == 1
            } else if a < self.ninp {
                self.uy >> (a - self.n) & 1 == 1
            } else {
                self.reduces(a, o)
            };
            if !ab {
                continue;
            }
            absorbed |= 1u128 << a;
            let mut v = if o == 0 { ni.ra[a] & !part } else { ni.ro[a] & part };
            while v != 0 {
                let c = v.trailing_zeros() as usize;
                v &= v - 1;
                for i in 0..nw {
                    lost[i] |= ni.privf[a][i] & self.cellpairs[c][i];
                }
            }
        }
        if lost[..nw].iter().all(|&x| x == 0) {
            return true;
        }
        let mut z = ni.outside | absorbed;
        while z != 0 {
            let w = z.trailing_zeros() as usize;
            z &= z - 1;
            if (0..nw).all(|i| lost[i] & !self.fun[w][i] == 0) {
                return true;
            }
        }
        false
    }

    fn f7_ok(&self, depth: usize, a_new: usize, last: bool, ni: &NI) -> bool {
        let nw = W;
        let mut rem = ni.uf;
        let sel = &self.sel[depth];
        for idx in 0..=sel.len() {
            let a = if idx < sel.len() { sel[idx] } else { a_new };
            if ni.outside >> a & 1 == 1 {
                for i in 0..nw {
                    rem[i] &= !self.fun[a][i];
                }
            }
        }
        if rem[..nw].iter().all(|&x| x == 0) {
            return true;
        }
        if last {
            return false;
        }
        let mut z = ni.outside;
        while z != 0 {
            let w = z.trailing_zeros() as usize;
            z &= z - 1;
            if (0..nw).all(|i| rem[i] & !self.fun[w][i] == 0) {
                return true;
            }
        }
        false
    }

    // F8 data: for every absorbed component a and every key cell c of its private up pairs
    // (AND: the one-cell p, OR: the zero-cell q), the nodes z outside I (or a itself) that
    // separate upward all private pairs of a at that cell.
    fn f8_prep(&self, ni: &mut NI) {
        let nw = W;
        let nn = self.nn;
        let all = if nn >= 128 { !0u128 } else { (1u128 << nn) - 1 };
        let notf = !self.target & self.mask;
        let nq = notf.count_ones() as usize;
        let qm = if nq == 64 { !0u64 } else { (1u64 << nq) - 1 };
        // zum0
        if !ni.umnz {
            ni.zum0 = all;
        } else {
            let mut z = ni.outside;
            let mut m = 0u128;
            while z != 0 {
                let w = z.trailing_zeros() as usize;
                z &= z - 1;
                if (0..nw).all(|i| ni.um[i] & !self.up[w][i] == 0) {
                    m |= 1u128 << w;
                }
            }
            ni.zum0 = m;
        }
        let both = ni.absorbed[0] | ni.absorbed[1];
        let mut x = both;
        while x != 0 {
            let a = x.trailing_zeros() as usize;
            x &= x - 1;
            let pr = &ni.privu[a];
            let cand = ni.outside | (1u128 << a);
            // AND keys: rows p
            if ni.absorbed[0] >> a & 1 == 1 {
                let mut ps = ni.pq[a].0;
                while ps != 0 {
                    let p = ps.trailing_zeros() as usize;
                    ps &= ps - 1;
                    let ip = self.ones_idx[p];
                    let off = ip * nq;
                    let (wi, bi) = (off / 64, off % 64);
                    let mut sl = pr[wi] >> bi;
                    if bi > 0 && bi + nq > 64 {
                        sl |= pr[wi + 1] << (64 - bi);
                    }
                    sl &= qm;
                    let qc = unsafe { std::arch::x86_64::_pdep_u64(sl, notf) };
                    let mut m = 0u128;
                    let mut z = cand;
                    while z != 0 {
                        let w = z.trailing_zeros() as usize;
                        z &= z - 1;
                        let t = self.tab[w];
                        if t >> p & 1 == 1 && t & qc == 0 {
                            m |= 1u128 << w;
                        }
                    }
                    ni.zc[(a) * 64 + p] = m;
                }
            }
            // OR keys: columns q
            if ni.absorbed[1] >> a & 1 == 1 {
                let mut qs = ni.pq[a].1;
                while qs != 0 {
                    let q = qs.trailing_zeros() as usize;
                    qs &= qs - 1;
                    let iq = self.zeros_idx[q];
                    let mut pc = 0u64;
                    let mut fc = self.target;
                    let mut ip = 0usize;
                    while fc != 0 {
                        let p = fc.trailing_zeros();
                        fc &= fc - 1;
                        let b = ip * nq + iq;
                        if pr[b / 64] >> (b % 64) & 1 == 1 {
                            pc |= 1u64 << p;
                        }
                        ip += 1;
                    }
                    let mut m = 0u128;
                    let mut z = cand;
                    while z != 0 {
                        let w = z.trailing_zeros() as usize;
                        z &= z - 1;
                        let t = self.tab[w];
                        if t >> q & 1 == 0 && pc & !t == 0 {
                            m |= 1u128 << w;
                        }
                    }
                    ni.zc[(MAXN + a) * 64 + q] = m;
                }
            }
        }
        ni.f8_ready = true;
    }

    fn f9_prep(&self, ni: &mut NI) {
        let notf = !self.target & self.mask;
        let nq = notf.count_ones() as usize;
        let qm = if nq == 64 { !0u64 } else { (1u64 << nq) - 1 };
        let both = ni.absorbed[0] | ni.absorbed[1];
        let mut x = both;
        while x != 0 {
            let a = x.trailing_zeros() as usize;
            x &= x - 1;
            let pf = &ni.privf[a];
            let cand = ni.outside | (1u128 << a);
            let mut keys = 0u64;
            if ni.absorbed[0] >> a & 1 == 1 {
                keys |= ni.ra[a];
            }
            if ni.absorbed[1] >> a & 1 == 1 {
                keys |= ni.ro[a];
            }
            while keys != 0 {
                let c = keys.trailing_zeros() as usize;
                keys &= keys - 1;
                let d = if self.target >> c & 1 == 1 {
                    let ip = self.ones_idx[c];
                    let off = ip * nq;
                    let (wi, bi) = (off / 64, off % 64);
                    let mut sl = pf[wi] >> bi;
                    if bi > 0 && bi + nq > 64 {
                        sl |= pf[wi + 1] << (64 - bi);
                    }
                    sl &= qm;
                    unsafe { std::arch::x86_64::_pdep_u64(sl, notf) }
                } else {
                    let iq = self.zeros_idx[c];
                    let mut pc = 0u64;
                    let mut fc = self.target;
                    let mut ip = 0usize;
                    while fc != 0 {
                        let p = fc.trailing_zeros();
                        fc &= fc - 1;
                        let b = ip * nq + iq;
                        if pf[b / 64] >> (b % 64) & 1 == 1 {
                            pc |= 1u64 << p;
                        }
                        ip += 1;
                    }
                    pc
                };
                let mut m = 0u128;
                let mut z = cand;
                while z != 0 {
                    let w = z.trailing_zeros() as usize;
                    z &= z - 1;
                    let t = self.tab[w];
                    if (t >> c & 1 == 1 && t & d == 0) || (t >> c & 1 == 0 && d & !t == 0) {
                        m |= 1u128 << w;
                    }
                }
                ni.zcf[a * 64 + c] = m;
            }
        }
        ni.f9_ready = true;
    }

    // F10 (new slack 1, see notes): the information check needs (a) one node outside the
    // new components that fun-separates uf(I') (pairs of uf(I) no outside operand
    // separates, and the surely lost fun-private pairs of absorbed operands), and either
    // (b) uf(I') empty (NOT branch) or (c) one such node that up-separates um(I')
    // (pairs of um(I) no outside operand separates, and the surely lost up-private pairs).
    fn s1_ok(&self, depth: usize, o: u8, part: u64, a_new: usize, ni: &NI) -> bool {
        let nw = W;
        let sel = &self.sel[depth];
        let n_ops = sel.len() + 1;
        let op_at = |i: usize| if i < sel.len() { sel[i] } else { a_new };
        let mut aout = 0u128;
        for i in 0..n_ops {
            let b = op_at(i);
            if ni.outside >> b & 1 == 1 {
                aout |= 1u128 << b;
            }
        }
        // (a)
        let mut remf_empty = true;
        let mut zf = !0u128;
        if ni.ufnz {
            let mut rem = ni.uf;
            let mut x = aout;
            while x != 0 {
                let b = x.trailing_zeros() as usize;
                x &= x - 1;
                for i in 0..nw {
                    rem[i] &= !self.fun[b][i];
                }
            }
            if rem[..nw].iter().any(|&v| v != 0) {
                remf_empty = false;
                let mut m = 0u128;
                let mut z = ni.outside;
                while z != 0 {
                    let w = z.trailing_zeros() as usize;
                    z &= z - 1;
                    if (0..nw).all(|j| rem[j] & !self.fun[w][j] == 0) {
                        m |= 1u128 << w;
                    }
                }
                if m == 0 {
                    return false;
                }
                zf = m;
            }
        }
        let mut lostf = false;
        let ab = ni.absorbed[o as usize];
        for i in 0..n_ops {
            let b = op_at(i);
            if ab >> b & 1 == 0 {
                continue;
            }
            let mut v = if o == 0 { ni.ra[b] & !part } else { ni.ro[b] & part };
            while v != 0 {
                let c = v.trailing_zeros() as usize;
                v &= v - 1;
                lostf = true;
                zf &= ni.zcf[b * 64 + c];
                if zf == 0 {
                    return false;
                }
            }
        }
        // (b)
        if self.allow_not && remf_empty && !lostf {
            return true;
        }
        // (c)
        let mut zm = if aout == 0 || !ni.umnz {
            ni.zum0
        } else {
            let mut ul = ni.um;
            let mut x = aout;
            while x != 0 {
                let b = x.trailing_zeros() as usize;
                x &= x - 1;
                for i in 0..nw {
                    ul[i] &= !self.up[b][i];
                }
            }
            if ul[..nw].iter().all(|&v| v == 0) {
                !0u128
            } else {
                let mut m = 0u128;
                let mut z = ni.outside;
                while z != 0 {
                    let w = z.trailing_zeros() as usize;
                    z &= z - 1;
                    if (0..nw).all(|i| ul[i] & !self.up[w][i] == 0) {
                        m |= 1u128 << w;
                    }
                }
                m
            }
        };
        if zm == 0 {
            return false;
        }
        let base = if o == 0 { 0 } else { MAXN };
        for i in 0..n_ops {
            let b = op_at(i);
            if ab >> b & 1 == 0 {
                continue;
            }
            let mut v = if o == 0 { ni.pq[b].0 & !part } else { ni.pq[b].1 & part };
            while v != 0 {
                let c = v.trailing_zeros() as usize;
                v &= v - 1;
                zm &= ni.zc[(base + b) * 64 + c];
                if zm == 0 {
                    return false;
                }
            }
        }
        true
    }

    // at most k nodes of cand whose (up or fun) bitsets cover u; needs ensure_masks
    #[inline]
    fn coverk(&self, u: &[u64; W], cand: u128, k: usize, f: bool) -> bool {
        let nw = W;
        let first = |v: &[u64; W]| -> usize {
            for j in 0..nw {
                if v[j] != 0 {
                    return j * 64 + v[j].trailing_zeros() as usize;
                }
            }
            usize::MAX
        };
        let p = first(u);
        if p == usize::MAX {
            return true;
        }
        if k == 0 {
            return false;
        }
        let pm = |p: usize| if f { self.upm[p] | self.dnm[p] } else { self.upm[p] };
        let sets = if f { &self.fun } else { &self.up };
        let mut z1s = cand & pm(p);
        if k == 1 {
            // the node must also cover the last pair
            let mut lp = p;
            for j in (0..nw).rev() {
                if u[j] != 0 {
                    lp = j * 64 + 63 - u[j].leading_zeros() as usize;
                    break;
                }
            }
            z1s &= pm(lp);
        }
        let last = |v: &[u64; W]| -> usize {
            for j in (0..nw).rev() {
                if v[j] != 0 {
                    return j * 64 + 63 - v[j].leading_zeros() as usize;
                }
            }
            0
        };
        let ck2 = self.ck2;
        let mut cand = cand;
        while z1s != 0 {
            let z1 = z1s.trailing_zeros() as usize;
            z1s &= z1s - 1;
            let s1 = &sets[z1];
            let mut r = [0u64; W];
            let mut nz = false;
            for j in 0..nw {
                r[j] = u[j] & !s1[j];
                nz |= r[j] != 0;
            }
            if !nz {
                return true;
            }
            if ck2 {
                // every cover containing z1 is explored in this branch
                cand &= !(1u128 << z1);
            }
            if k >= 3 {
                if self.coverk(&r, cand, k - 1, f) {
                    return true;
                }
                continue;
            }
            if k == 2 {
                let p2 = first(&r);
                let mut z2s = cand & pm(p2);
                if ck2 {
                    z2s &= pm(last(&r));
                }
                while z2s != 0 {
                    let z2 = z2s.trailing_zeros() as usize;
                    z2s &= z2s - 1;
                    if (0..nw).all(|j| r[j] & !sets[z2][j] == 0) {
                        return true;
                    }
                }
            }
        }
        false
    }

    // F11 (see notes): lower bounds on uf(I') and um(I') valid for every completion of the
    // chosen operands that keeps the new slack sn: pairs that no component outside the
    // absorbed operands separates and that the gate surely does not separate, plus pairs of
    // uf(I) / um(I) that no outside operand separates.  Then the information check with
    // slack sn needs: fun sn-cover of Uf, and (mono sn-cover of Uu, or fun (sn-1)-cover of Uf).
    fn gx_root(&self, ni: &NI) -> GL {
        let nw = W;
        let mut g = GL { cf: [[0; W]; GLK], cu: [[0; W]; GLK], remf: ni.uf, remu: ni.um, aabs: 0, pr: [0; W], pc: [0; W] };
        let all = if self.nn >= 128 { !0u128 } else { (1u128 << self.nn) - 1 };
        let mut x = all & !ni.outside;
        while x != 0 {
            let j = x.trailing_zeros() as usize;
            x &= x - 1;
            for i in 0..nw {
                for k in (1..GLK).rev() {
                    g.cf[k][i] |= g.cf[k - 1][i] & self.fun[j][i];
                    g.cu[k][i] |= g.cu[k - 1][i] & self.up[j][i];
                }
                g.cf[0][i] |= self.fun[j][i];
                g.cu[0][i] |= self.up[j][i];
            }
        }
        g
    }

    #[inline]
    fn gx_child(&self, g: &GL, o: u8, a: usize, ni: &NI) -> GL {
        let nw = W;
        let mut c = *g;
        for i in 0..nw {
            if o == 0 {
                c.pr[i] |= self.dfull[i] & !self.rin[a][i];
                c.pc[i] |= self.dfull[i] & !self.cin[a][i];
            } else {
                c.pr[i] |= self.rin[a][i];
                c.pc[i] |= self.cin[a][i];
            }
        }
        if ni.outside >> a & 1 == 1 {
            for i in 0..nw {
                c.remf[i] &= !self.fun[a][i];
                c.remu[i] &= !self.up[a][i];
            }
        } else if ni.absorbed[o as usize] >> a & 1 == 1 {
            c.aabs |= 1u128 << a;
            for i in 0..nw {
                for k in 0..GLK - 1 {
                    c.cf[k][i] = g.cf[k + 1][i] | (g.cf[k][i] & !self.fun[a][i]);
                    c.cu[k][i] = g.cu[k + 1][i] | (g.cu[k][i] & !self.up[a][i]);
                }
            }
        }
        c
    }

    // nodes that can be a non-reducing operand when the new slack becomes 0: then
    // uu(I') must be empty, so for the pairs no remaining component separates, the one-cell
    // must be inside the gate table (AND) / the zero-cell outside it (OR), and the operand itself must
    // up-separate remu (if it is outside I; otherwise remu must be empty); likewise remf.
    fn gx_nonred_mask(&self, g: &GL, o: u8, ni: &NI) -> u128 {
        let nw = W;
        let mut p0u = [0u64; W];
        let mut bad = false;
        let mut remz = true;
        for i in 0..nw {
            p0u[i] = self.dfull[i] & !g.cu[0][i];
            let p0f = self.dfull[i] & !g.cf[0][i];
            if o == 0 {
                bad |= p0u[i] & g.pr[i] != 0;
            } else {
                bad |= p0u[i] & g.pc[i] != 0;
            }
            bad |= p0f & g.pr[i] & g.pc[i] != 0;
            remz &= g.remu[i] == 0 && g.remf[i] == 0;
        }
        if bad {
            return 0;
        }
        let all = if self.nn >= 128 { !0u128 } else { (1u128 << self.nn) - 1 };
        let mut m = 0u128;
        let mut x = if remz { all } else { ni.outside };
        while x != 0 {
            let w = x.trailing_zeros() as usize;
            x &= x - 1;
            // AND: pairs of p0u need p in the table (p0u inside rin); OR: q outside (p0u disjoint from cin)
            let ok = (0..nw).all(|i| {
                (if o == 0 { p0u[i] & !self.rin[w][i] } else { p0u[i] & self.cin[w][i] }) == 0
                    && g.remu[i] & !self.up[w][i] == 0
                    && g.remf[i] & !self.fun[w][i] == 0
            });
            if ok {
                m |= 1u128 << w;
            }
        }
        m
    }

    // PN: the information check (without the unate cover) of NOT(a), from the node data.
    // NOT(a) separates the same pairs as a (fun), up(NOT a) = dn(a). If a is a component
    // it is replaced (I' = I - a + g, O' = O + a), else I' = I + g, O' = O.
    fn pre_not(&self, g: &GL, ni: &NI, a: usize, red: bool, sl: usize) -> bool {
        let nw = W;
        let mut uf = [0u64; W];
        let mut um = [0u64; W];
        let mut cand = ni.outside;
        for i in 0..nw {
            if red && ni.outside >> a & 1 == 0 {
                let ru = g.cu[1][i] | (g.cu[0][i] & !self.up[a][i]);
                uf[i] = self.dfull[i] & !g.cf[0][i];
                um[i] = self.dfull[i] & !ru & !self.dn[a][i];
            } else {
                uf[i] = self.dfull[i] & !g.cf[0][i] & !self.fun[a][i];
                um[i] = self.dfull[i] & !g.cu[0][i] & !self.dn[a][i];
            }
        }
        let absa = red && ni.outside >> a & 1 == 0;
        if absa {
            cand |= 1u128 << a;
        }
        if !self.coverk(&uf, cand, sl, true) {
            return false;
        }
        if self.coverk(&um, cand, sl, false) {
            return true;
        }
        if !(self.allow_not && sl >= 1 && self.coverk(&uf, cand, sl - 1, true)) {
            return false;
        }
        if !self.use_nb {
            return true;
        }
        // NB for NOT(a): g = NOT a covers dn(a) when oriented up and up(a) when oriented down
        let mut q0 = [0u64; W];
        let mut s1 = [0u64; W];
        for i in 0..nw {
            let (c1, c2) = if absa {
                (g.cf[1][i] | (g.cf[0][i] & !self.fun[a][i]), g.cf[2][i] | (g.cf[1][i] & !self.fun[a][i]))
            } else {
                (g.cf[0][i], g.cf[1][i])
            };
            q0[i] = self.dfull[i] & !c1;
            s1[i] = c1 & !c2;
        }
        let all = if self.nn >= 128 { !0u128 } else { (1u128 << self.nn) - 1 };
        let mut rset = all & !ni.outside;
        if absa {
            rset &= !(1u128 << a);
        }
        let b = sl - 1;
        let mut t = [0u64; W];
        let mut e = [0u64; W];
        for orient in 0..2 {
            let cov = if orient == 0 { &self.dn[a] } else { &self.up[a] };
            for i in 0..nw {
                t[i] = q0[i] & !cov[i];
                e[i] = s1[i] & !cov[i];
            }
            if self.nb_case(&t, &e, rset, b, cand) {
                return true;
            }
        }
        if b >= 1 {
            for i in 0..nw {
                t[i] = q0[i] & !self.fun[a][i];
                e[i] = s1[i] & !self.fun[a][i];
            }
            return self.nb_case(&t, &e, rset, b - 1, cand);
        }
        false
    }

    fn gx_code(&self, g: &GL, o: u8, a: usize, ni: &NI, sn: usize) -> u8 {
        let nw = W;
        let mut rr = [0u64; W];
        let mut cc = [0u64; W];
        let mut uf = [0u64; W];
        let mut ufz = true;
        let outa = ni.outside >> a & 1 == 1;
        let absa = !outa && ni.absorbed[o as usize] >> a & 1 == 1;
        let mut cand = ni.outside | g.aabs;
        if absa {
            cand |= 1u128 << a;
        }
        if self.gxb {
            let am = (absa as u64).wrapping_neg();
            let om = (outa as u64).wrapping_neg();
            let ri = &self.orin[o as usize][a];
            let ci = &self.ocin[o as usize][a];
            let fa = &self.fun[a];
            let mut acc = 0u64;
            for i in 0..W {
                let r = g.pr[i] | ri[i];
                let c = g.pc[i] | ci[i];
                rr[i] = r;
                cc[i] = c;
                let rf = (g.cf[0][i] & !(am & fa[i])) | (am & g.cf[1][i]);
                let rem = g.remf[i] & !(om & fa[i]);
                uf[i] = (self.dfull[i] & !rf & r & c) | rem;
                acc |= uf[i];
            }
            ufz = acc == 0;
        } else {
        for i in 0..nw {
            let (r, c) = if o == 0 {
                (g.pr[i] | (self.dfull[i] & !self.rin[a][i]), g.pc[i] | (self.dfull[i] & !self.cin[a][i]))
            } else {
                (g.pr[i] | self.rin[a][i], g.pc[i] | self.cin[a][i])
            };
            rr[i] = r;
            cc[i] = c;
            let rf = if absa { g.cf[1][i] | (g.cf[0][i] & !self.fun[a][i]) } else { g.cf[0][i] };
            let rem = if outa { g.remf[i] & !self.fun[a][i] } else { g.remf[i] };
            uf[i] = (self.dfull[i] & !rf & r & c) | rem;
            ufz &= uf[i] == 0;
        }
        }
        if !self.use_nb && self.allow_not && sn >= 1 && ufz {
            return 5;
        }
        if let Some(cm) = &self.cmeas {
            let mut h = hmix(sn as u128, cand as u64);
            h = hmix(h, (cand >> 64) as u64);
            for i in 0..nw { h = hmix(h, uf[i]); }
            cm.lock().unwrap().see(0, h);
            let mut h2 = h;
            let mut x = cand;
            while x != 0 { let j = x.trailing_zeros() as usize; x &= x - 1; h2 = hmix(h2, self.tab[j]); }
            cm.lock().unwrap().see(4 + sn.min(3), h2);
        }
        if !self.coverk(&uf, cand, sn, true) {
            return 0;
        }
        let mut uu = [0u64; W];
        if self.gxb {
            let am = (absa as u64).wrapping_neg();
            let om = (outa as u64).wrapping_neg();
            let ua = &self.up[a];
            let side = if o == 0 { &rr } else { &cc };
            for i in 0..W {
                let ru = (g.cu[0][i] & !(am & ua[i])) | (am & g.cu[1][i]);
                let remu = g.remu[i] & !(om & ua[i]);
                uu[i] = (self.dfull[i] & !ru & side[i]) | remu;
            }
        } else {
        for i in 0..nw {
            let ru = if absa { g.cu[1][i] | (g.cu[0][i] & !self.up[a][i]) } else { g.cu[0][i] };
            let remu = if outa { g.remu[i] & !self.up[a][i] } else { g.remu[i] };
            let side = if o == 0 { rr[i] } else { cc[i] };
            uu[i] = (self.dfull[i] & !ru & side) | remu;
        }
        }
        if let Some(cm) = &self.cmeas {
            let mut h = hmix(sn as u128 + 99, cand as u64);
            h = hmix(h, (cand >> 64) as u64);
            for i in 0..nw { h = hmix(h, uu[i]); }
            cm.lock().unwrap().see(1, h);
        }
        if self.coverk(&uu, cand, sn, false) {
            return 1;
        }
        if !(self.allow_not && sn >= 1 && (if sn == 1 { ufz } else { self.coverk(&uf, cand, sn - 1, true) })) {
            return 2;
        }
        if !self.use_nb {
            return 4;
        }
        // NB: operand-level unate condition (see notes). q0 = pairs no node of R separates,
        // remf = pairs of uf(I) no outside operand separates; rr / cc as above.
        let mut t1 = [0u64; W];
        let mut t2 = [0u64; W];
        let mut t3 = [0u64; W];
        for i in 0..nw {
            let rf = if absa { g.cf[1][i] | (g.cf[0][i] & !self.fun[a][i]) } else { g.cf[0][i] };
            let q0 = self.dfull[i] & !rf;
            let rem = if outa { g.remf[i] & !self.fun[a][i] } else { g.remf[i] };
            t1[i] = (q0 & rr[i]) | rem;
            t2[i] = (q0 & cc[i]) | rem;
            t3[i] = q0 & rr[i] & cc[i];
        }
        let b = sn - 1;
        let mut s1 = [0u64; W];
        for i in 0..nw {
            s1[i] = if absa {
                let c1 = g.cf[1][i] | (g.cf[0][i] & !self.fun[a][i]);
                let c2 = g.cf[2][i] | (g.cf[1][i] & !self.fun[a][i]);
                c1 & !c2
            } else {
                g.cf[0][i] & !g.cf[1][i]
            };
        }
        let all = if self.nn >= 128 { !0u128 } else { (1u128 << self.nn) - 1 };
        let mut rset = all & !ni.outside & !g.aabs;
        if absa {
            rset &= !(1u128 << a);
        }
        let mut e1 = [0u64; W];
        let mut e2 = [0u64; W];
        let mut e3 = [0u64; W];
        for i in 0..nw {
            e1[i] = s1[i] & rr[i];
            e2[i] = s1[i] & cc[i];
            e3[i] = s1[i] & rr[i] & cc[i];
        }
        if self.nb_case(&t1, &e1, rset, b, cand) || self.nb_case(&t2, &e2, rset, b, cand) {
            return 4;
        }
        if b >= 1 && self.nb_case(&t3, &e3, rset, b - 1, cand) {
            4
        } else {
            3
        }
    }

    // one case of NB: t = pairs neither R nor g can cover, e = pairs with exactly one
    // R-separator that g cannot cover; b paid (node, orientation) choices.
    fn nb_case(&self, t: &[u64; W], e: &[u64; W], rset: u128, b: usize, cand: u128) -> bool {
        let nw = W;
        if b >= 2 {
            return self.ocoverk(t, cand, b);
        }
        let tz = t[..nw].iter().all(|&x| x == 0);
        if b == 0 && !tz {
            return false;
        }
        // conflicts: R nodes forced both ways
        let mut cw = [0usize; 128];
        let mut nc = 0usize;
        let mut x = rset;
        while x != 0 {
            let w = x.trailing_zeros() as usize;
            x &= x - 1;
            let mut u = false;
            let mut d = false;
            for i in 0..nw {
                u |= e[i] & self.up[w][i] != 0;
                d |= e[i] & self.dn[w][i] != 0;
            }
            if u && d {
                if b == 0 {
                    return false;
                }
                cw[nc] = w;
                nc += 1;
            }
        }
        if b == 0 {
            return true;
        }
        if nc == 0 {
            return self.ocoverk(t, cand, 1);
        }
        // b == 1: one (node, orientation) must cover t and one side of every conflict
        let all = if self.nn >= 128 { !0u128 } else { (1u128 << self.nn) - 1 };
        // NBX (round 6): a node that covers t covers its first pair p0, so only the nodes in the
        // per-pair mask of p0 (valid for nodes < mnn; later nodes are all kept) are tried
        let p0 = if self.nbx { (0..nw).find(|&i| t[i] != 0).map(|i| i * 64 + t[i].trailing_zeros() as usize) } else { None };
        let low = if self.mnn >= 128 { !0u128 } else { (1u128 << self.mnn) - 1 };
        for orient in 0..2 {
            let sets = if orient == 0 { &self.up } else { &self.dn };
            let mut zs = match p0 {
                Some(p) => ((if orient == 0 { self.upm[p] } else { self.dnm[p] }) & low | !low) & all,
                None => all,
            };
            while zs != 0 {
                let z = zs.trailing_zeros() as usize;
                zs &= zs - 1;
                let cov = &sets[z];
                if !(0..nw).all(|i| t[i] & !cov[i] == 0) {
                    continue;
                }
                let ok = cw[..nc].iter().all(|&w| {
                    (0..nw).all(|i| e[i] & self.up[w][i] & !cov[i] == 0) || (0..nw).all(|i| e[i] & self.dn[w][i] & !cov[i] == 0)
                });
                if ok {
                    return true;
                }
            }
        }
        false
    }

    // at most k (node, orientation) choices of nodes in cand covering u (up[w] or dn[w])
    fn ocoverk(&self, u: &[u64; W], cand: u128, k: usize) -> bool {
        let nw = W;
        let mut p = usize::MAX;
        for j in 0..nw {
            if u[j] != 0 {
                p = j * 64 + u[j].trailing_zeros() as usize;
                break;
            }
        }
        if p == usize::MAX {
            return true;
        }
        if k == 0 {
            return false;
        }
        for orient in 0..2 {
            let (pm, sets) = if orient == 0 { (self.upm[p], &self.up) } else { (self.dnm[p], &self.dn) };
            let mut ws = cand & pm;
            while ws != 0 {
                let w = ws.trailing_zeros() as usize;
                ws &= ws - 1;
                let mut r = [0u64; W];
                let mut nz = false;
                for j in 0..nw {
                    r[j] = u[j] & !sets[w][j];
                    nz |= r[j] != 0;
                }
                if !nz {
                    return true;
                }
                if k >= 2 && self.ocoverk(&r, cand, k - 1) {
                    return true;
                }
            }
        }
        false
    }

    // F9 monotone branch on pair level: is there a set of at most two nodes, outside the
    // new components (outside nodes and the absorbed operands), that up-separates all
    // surely lost up-private pairs L and the pairs of um(I) that no outside operand separates?
    fn f9_mono2(&self, depth: usize, o: u8, part: u64, a_new: usize, ni: &NI) -> bool {
        let nw = W;
        let sel = &self.sel[depth];
        let n_ops = sel.len() + 1;
        let op_at = |i: usize| if i < sel.len() { sel[i] } else { a_new };
        let mut l = [0u64; W];
        let mut t = ni.um;
        let mut cands = ni.outside;
        for i in 0..n_ops {
            let b = op_at(i);
            if ni.outside >> b & 1 == 1 {
                for j in 0..nw {
                    t[j] &= !self.up[b][j];
                }
                continue;
            }
            if ni.absorbed[o as usize] >> b & 1 == 0 {
                continue;
            }
            cands |= 1u128 << b;
            let mut v = if o == 0 { ni.pq[b].0 & !part } else { ni.pq[b].1 & part };
            while v != 0 {
                let c = v.trailing_zeros() as usize;
                v &= v - 1;
                for j in 0..nw {
                    l[j] |= ni.privu[b][j] & self.cellpairs[c][j];
                }
            }
        }
        for j in 0..nw {
            t[j] |= l[j];
        }
        // first pair of T
        let mut first = None;
        for j in 0..nw {
            if t[j] != 0 {
                first = Some((j, t[j].trailing_zeros()));
                break;
            }
        }
        let (fj, fb) = match first {
            None => return true,
            Some(x) => x,
        };
        let mut z1s = cands;
        while z1s != 0 {
            let z1 = z1s.trailing_zeros() as usize;
            z1s &= z1s - 1;
            if self.up[z1][fj] >> fb & 1 == 0 {
                continue;
            }
            let mut r = [0u64; W];
            let mut nz = false;
            for j in 0..nw {
                r[j] = t[j] & !self.up[z1][j];
                nz |= r[j] != 0;
            }
            if !nz {
                return true;
            }
            let mut z2s = cands;
            while z2s != 0 {
                let z2 = z2s.trailing_zeros() as usize;
                z2s &= z2s - 1;
                if (0..nw).all(|j| r[j] & !self.up[z2][j] == 0) {
                    return true;
                }
            }
        }
        false
    }

    // F9 (new slack <= 2, see notes): two nodes outside the new components must separate
    // all surely lost up-private pairs (monotone branch), or one node all surely lost
    // fun-private pairs and the pairs of uf(I) the operands do not separate (NOT branch).
    fn f9_ok(&self, depth: usize, o: u8, part: u64, a_new: usize, pwf: bool, ni: &NI) -> bool {
        let nw = W;
        let sel = &self.sel[depth];
        let n_ops = sel.len() + 1;
        let op_at = |i: usize| if i < sel.len() { sel[i] } else { a_new };
        let base = if o == 0 { 0 } else { MAXN };
        // monotone branch: 2-hitting set of the items
        let mut items = [0u128; 64];
        let mut ni_ = 0usize;
        let mut all = !0u128;
        for i in 0..n_ops {
            let b = op_at(i);
            if ni.absorbed[o as usize] >> b & 1 == 0 {
                continue;
            }
            let mut v = if o == 0 { ni.pq[b].0 & !part } else { ni.pq[b].1 & part };
            while v != 0 {
                let c = v.trailing_zeros() as usize;
                v &= v - 1;
                let m = ni.zc[(base + b) * 64 + c];
                all &= m;
                if ni_ < 64 {
                    items[ni_] = m;
                    ni_ += 1;
                } else {
                    return true;
                }
            }
        }
        if all != 0 {
            return true;
        }
        if self.f9_mono2(depth, o, part, a_new, ni) {
            return true;
        }
        if !self.allow_not {
            return false;
        }
        // NOT branch: one node z for the fun-lost pairs and the rest of uf(I)
        let mut zint;
        if ni.ufnz {
            let mut rem = ni.uf;
            for i in 0..n_ops {
                let b = op_at(i);
                if ni.outside >> b & 1 == 1 {
                    for j in 0..nw {
                        rem[j] &= !self.fun[b][j];
                    }
                }
            }
            if rem[..nw].iter().any(|&v| v != 0) {
                let mut m = 0u128;
                let mut z = ni.outside;
                while z != 0 {
                    let w = z.trailing_zeros() as usize;
                    z &= z - 1;
                    if (0..nw).all(|j| rem[j] & !self.fun[w][j] == 0) {
                        m |= 1u128 << w;
                    }
                }
                zint = m;
            } else {
                zint = !0u128;
            }
        } else {
            zint = !0u128;
        }
        if pwf {
            return zint != 0;
        }
        for i in 0..n_ops {
            let b = op_at(i);
            if ni.absorbed[o as usize] >> b & 1 == 0 {
                continue;
            }
            let mut v = if o == 0 { ni.ra[b] & !part } else { ni.ro[b] & part };
            while v != 0 {
                let c = v.trailing_zeros() as usize;
                v &= v - 1;
                zint &= ni.zcf[b * 64 + c];
                if zint == 0 {
                    return false;
                }
            }
        }
        zint != 0
    }

    // F8 (new slack 1, see notes): called when the chosen operands are not pairwise
    // up-compatible, i.e. some up-private pair of an absorbed operand is surely lost.
    // Then the information check can only pass through its monotone branch with ONE
    // node z outside the new components separating all lost pairs (and um(I) minus
    // what outside operands separate), unless the NOT branch is still possible.
    fn f8_ok(&self, depth: usize, o: u8, part: u64, a_new: usize, pwf: bool, ni: &NI) -> bool {
        let nw = W;
        let sel = &self.sel[depth];
        let n_ops = sel.len() + 1;
        let op_at = |i: usize| if i < sel.len() { sel[i] } else { a_new };
        let mut aout = 0u128;
        for i in 0..n_ops {
            let b = op_at(i);
            if ni.outside >> b & 1 == 1 {
                aout |= 1u128 << b;
            }
        }
        if pwf && self.allow_not {
            // NOT branch possible unless some pair of uf(I) stays unseparated
            if !ni.ufnz {
                return true;
            }
            let mut rem = ni.uf;
            let mut x = aout;
            while x != 0 {
                let b = x.trailing_zeros() as usize;
                x &= x - 1;
                for i in 0..nw {
                    rem[i] &= !self.fun[b][i];
                }
            }
            if rem[..nw].iter().all(|&v| v == 0) {
                return true;
            }
        }
        let mut zint = if aout == 0 || !ni.umnz {
            ni.zum0
        } else {
            let mut ul = ni.um;
            let mut x = aout;
            while x != 0 {
                let b = x.trailing_zeros() as usize;
                x &= x - 1;
                for i in 0..nw {
                    ul[i] &= !self.up[b][i];
                }
            }
            if ul[..nw].iter().all(|&v| v == 0) {
                !0u128
            } else {
                let mut m = 0u128;
                let mut z = ni.outside;
                while z != 0 {
                    let w = z.trailing_zeros() as usize;
                    z &= z - 1;
                    if (0..nw).all(|i| ul[i] & !self.up[w][i] == 0) {
                        m |= 1u128 << w;
                    }
                }
                m
            }
        };
        let base = if o == 0 { 0 } else { MAXN };
        for i in 0..n_ops {
            let b = op_at(i);
            if ni.absorbed[o as usize] >> b & 1 == 0 {
                continue;
            }
            let mut v = if o == 0 { ni.pq[b].0 & !part } else { ni.pq[b].1 & part };
            while v != 0 {
                let c = v.trailing_zeros() as usize;
                v &= v - 1;
                zint &= ni.zc[(base + b) * 64 + c];
                if zint == 0 {
                    return false;
                }
            }
        }
        zint != 0
    }

    fn compat_graph(&self, ni: &mut NI) {
        let nn = self.nn;
        let all = if nn >= 128 { !0u128 } else { (1u128 << nn) - 1 };
        for o in 0..2usize {
            let mut ab = 0u128;
            for a in 0..nn {
                let x = if a < self.n {
                    self.ux >> a & 1 == 1
                } else if a < self.ninp {
                    self.uy >> (a - self.n) & 1 == 1
                } else {
                    self.reduces(a, o as u8)
                };
                if x {
                    ab |= 1u128 << a;
                }
                ni.compat[o][a] = all;
            }
            ni.absorbed[o] = ab;
            for a in 0..nn {
                ni.fcompat[o][a] = all;
            }
            if self.use_f8 || self.use_f9 || self.use_f10 {
                let mut x = ab;
                while x != 0 {
                    let a = x.trailing_zeros() as usize;
                    x &= x - 1;
                    let req = if o == 0 { ni.ra[a] } else { ni.ro[a] };
                    if req == 0 {
                        continue;
                    }
                    for b in 0..nn {
                        let bad = if o == 0 { req & !self.tab[b] != 0 } else { req & self.tab[b] != 0 };
                        if bad {
                            ni.fcompat[o][a] &= !(1u128 << b);
                            ni.fcompat[o][b] &= !(1u128 << a);
                        }
                    }
                }
            }
            let mut x = ab;
            while x != 0 {
                let a = x.trailing_zeros() as usize;
                x &= x - 1;
                let req = if o == 0 { ni.pq[a].0 } else { ni.pq[a].1 };
                if req == 0 {
                    continue;
                }
                for b in 0..nn {
                    let bad = if o == 0 { req & !self.tab[b] != 0 } else { req & self.tab[b] != 0 };
                    if bad {
                        ni.compat[o][a] &= !(1u128 << b);
                        ni.compat[o][b] &= !(1u128 << a);
                    }
                }
            }
        }
    }

    fn dfs(&mut self, depth: usize, used: usize) -> bool {
        if depth == self.split_depth {
            let pre: Vec<(u8, Vec<usize>)> = (0..depth).map(|d| (self.dop[d], self.sel[d].clone())).collect();
            self.jobs.push(pre);
            return false;
        }
        // work donation: while some worker is idle, hand this subtree over as a new job
        if depth >= self.don_lo && depth <= self.don_hi {
            if let Some(sh) = &self.share {
                // DON_MINSLACK: only hand over subtrees whose root has slack >= this (slack 0 and 1
                // subtrees are tiny since RO/RO1/RON; handing them over costs more than it saves)
                if sh.idle.load(Ordering::Relaxed) > 0 && (self.don_minslack <= 0 || self.k as i32 - used as i32 + 1 - self.comps() >= self.don_minslack) {
                    let pre: Job = (0..depth).map(|d| (self.dop[d], self.sel[d].clone())).collect();
                    sh.queue.lock().unwrap().0.push(pre);
                    self.stats.donated += 1;
                    return false;
                }
            }
        }
        self.nodes += 1;
        if self.prof {
            if self.stats.depth_nodes.len() <= depth {
                self.stats.depth_nodes.resize(depth + 1, 0);
            }
            self.stats.depth_nodes[depth] += 1;
        }
        if self.nodes & 0x3FF == 0 {
            if self.nodes > self.job_limit {
                self.job_abort = true;
                self.timed_out = true;
            } else if Instant::now() > self.deadline || self.abort.load(Ordering::Relaxed) {
                self.timed_out = true;
            }
        }
        if self.timed_out {
            return false;
        }
        let r = self.k - used;
        let comps = self.comps();
        let slack = r as i32 + 1 - comps;
        if slack < 0 {
            return false;
        }
        if self.tt_meas.is_some() {
            let (k1, k2) = self.state_keys(used);
            let tm = self.tt_meas.as_mut().unwrap();
            if !tm.0.insert(k1) { self.stats.tt_rep[0] += 1; }
            if !tm.1.insert(k2) { self.stats.tt_rep[1] += 1; }
        }
        if self.prof {
            self.stats.node_slack[(slack as usize).min(7)] += 1;
            if self.pslack.len() <= depth { self.pslack.resize(depth + 1, 0); }
            self.pslack[depth] = slack;
            if depth > 0 { let ps = self.pslack[depth - 1]; self.stats.trans_slack[(ps as usize).min(7)][(slack as usize).min(7)] += 1; }
        }
        while self.sel.len() <= depth {
            self.sel.push(Vec::new());
            self.dop.push(0);
        }
        self.sel[depth].clear();
        // per-depth NI buffers, reused (taken out of self while the subsets run)
        let mut nibuf: Option<Box<NI>> = None;
        if slack <= self.info_max && self.use_f4 {
            while self.nis.len() <= depth {
                self.nis.push(None);
            }
            let mut b = self.nis[depth].take().unwrap_or_else(|| {
                Box::new(NI { pq: [(0, 0); MAXN], ra: [0; MAXN], ro: [0; MAXN], privf: [[0; W]; MAXN], uf: [0; W], outside: 0, compat: [[0; MAXN]; 2], absorbed: [0; 2], ufnz: false, fcompat: [[0; MAXN]; 2], privu: [[0; W]; MAXN], um: [0; W], umnz: false, zum0: 0, zc: vec![0u128; 2 * MAXN * 64], f8_ready: false, zcf: vec![0u128; MAXN * 64], f9_ready: false, f10_ready: false })
            });
            self.private_cells(&mut b);
            self.compat_graph(&mut b);
            b.f8_ready = false;
            b.f9_ready = false;
            b.f10_ready = false;
            if self.use_f10 && slack >= 1 {
                self.f8_prep(&mut b);
                self.f9_prep(&mut b);
                b.f10_ready = true;
            }
            if self.use_f8 && slack >= 1 && !b.f8_ready {
                self.f8_prep(&mut b);
            }
            if self.use_f9 && slack >= 2 && !b.f9_ready {
                if !b.f8_ready {
                    self.f8_prep(&mut b);
                }
                self.f9_prep(&mut b);
            }
            nibuf = Some(b);
        }
        if self.use_f11 && nibuf.is_some() {
            self.ensure_masks();
        }
        let pq = nibuf.as_deref();
        let gl0 = match pq {
            Some(ni) if self.use_f11 => Some(self.gx_root(ni)),
            _ => None,
        };
        let not_last = self.order & 2 != 0;
        let (save_cap, save_b) = (self.nr_cap, self.pass_b);
        self.nr_cap = i32::MAX;
        self.pass_b = false;
        if !not_last && self.not_phase(depth, used, slack, r, pq, gl0.as_ref()) {
            return true;
        }
        let n_before = self.nodes;
        let mut found = false;
        let two = self.order & 4 != 0 && slack > 0;
        for pass in 0..(if two { 2 } else { 1 }) {
            if two {
                self.nr_cap = if pass == 0 { 0 } else { i32::MAX };
                self.pass_b = pass == 1;
            }
            for oi in 0..2u8 {
                let o = if self.order & 1 != 0 { 1 - oi } else { oi };
                let init = if o == 0 { self.mask } else { 0 };
                if self.subsets(depth, used, o, 0, init, 0, slack, r, pq, 0, self.ux, self.uy, !0u128, !0u128, true, true, gl0.as_ref(), 0) {
                    found = true;
                    break;
                }
            }
            self.nr_cap = i32::MAX;
            self.pass_b = false;
            if found {
                break;
            }
        }
        if !found && not_last && self.not_phase(depth, used, slack, r, pq, gl0.as_ref()) {
            found = true;
        }
        self.nr_cap = save_cap;
        self.pass_b = save_b;
        if let Some(b) = nibuf {
            self.nis[depth] = Some(b);
        }
        if self.prof && self.nodes == n_before { self.stats.leaf_slack[(slack as usize).min(7)] += 1; }
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn not_phase(&mut self, depth: usize, used: usize, slack: i32, r: usize, pq: Option<&NI>, gl0: Option<&GL>) -> bool {
        if self.allow_not {
            for a in 0..self.nn {
                if self.op[a] == 2 {
                    continue;
                }
                let red = self.reduces(a, 2);
                if slack < if red { 1 } else { 2 } {
                    continue;
                }
                let sl = slack - if red { 1 } else { 2 };
                if self.use_pn && r > 1 && sl <= self.info_max {
                    if let (Some(g), Some(ni)) = (gl0, pq) {
                        if !self.pre_not(g, ni, a, red, sl as usize) {
                            self.stats.pn_prune += 1;
                            continue;
                        }
                    }
                }
                let t = !self.tab[a] & self.mask;
                self.sel[depth].clear();
                self.sel[depth].push(a);
                if self.place(depth, used, 2, t, 1, pq) {
                    return true;
                }
            }
            self.sel[depth].clear();
        }
        false
    }

    fn reset_root(&mut self, r: usize, q: usize) {
        for j in (self.ninp..self.mnn).rev() {
            self.clear_cover(j);
        }
        self.mnn = self.mnn.min(self.ninp);
        self.nn = self.ninp;
        self.ux = (1u32 << r) - 1;
        self.uy = (1u32 << q) - 1;
        self.gates.clear();
    }

    // replay a job prefix from the root state; returns the cost used
    fn replay(&mut self, pre: &[(u8, Vec<usize>)]) -> usize {
        let mut used = 0;
        for (d, (o, args)) in pre.iter().enumerate() {
            let t = match o {
                2 => !self.tab[args[0]] & self.mask,
                0 => args.iter().fold(self.mask, |acc, &a| acc & self.tab[a]),
                _ => args.iter().fold(0, |acc, &a| acc | self.tab[a]),
            };
            while self.sel.len() <= d {
                self.sel.push(Vec::new());
                self.dop.push(0);
            }
            self.sel[d].clear();
            self.sel[d].extend_from_slice(args);
            self.dop[d] = *o;
            self.apply(*o, args, t);
            self.sym_push(d, t);
            let g = self.nn - 1;
            self.set_cover(g);
            used += if *o == 2 { 1 } else { args.len() - 1 };
        }
        used
    }
}

fn row_mask_rq(_r: usize, q: usize, u: usize) -> u64 {
    ((1u64 << q) - 1) << (u * q)
}
fn col_mask_rq(r: usize, q: usize, v: usize) -> u64 {
    let mut m = 0;
    for u in 0..r {
        m |= 1u64 << (u * q + v);
    }
    m
}
fn row_mask(n: usize, u: usize) -> u64 {
    ((1u64 << n) - 1) << (u * n)
}
fn col_mask(n: usize, v: usize) -> u64 {
    let mut m = 0;
    for u in 0..n {
        m |= 1u64 << (u * n + v);
    }
    m
}

fn threshold_grid(t: &[usize]) -> u64 {
    let n = t.len();
    let mut a = 0u64;
    for u in 0..n {
        for v in 0..n {
            let c = (0..=u).filter(|&i| t[i] <= v).count();
            if c % 2 == 1 {
                a |= 1u64 << (u * n + v);
            }
        }
    }
    a
}

fn to_binary(ninp: usize, gates: &[Gate]) -> Vec<(u8, usize, usize)> {
    let mut out = Vec::new();
    let mut map: Vec<usize> = (0..ninp).collect();
    for g in gates {
        if g.op == 2 {
            out.push((2, map[g.args[0] as usize], map[g.args[0] as usize]));
        } else {
            let mut cur = map[g.args[0] as usize];
            for &a in &g.args[1..] {
                out.push((g.op, cur, map[a as usize]));
                cur = ninp + out.len() - 1;
            }
        }
        map.push(ninp + out.len() - 1);
    }
    out
}

fn verify(r: usize, q: usize, target: u64, bin: &[(u8, usize, usize)], allow_not: bool) -> bool {
    let ninp = r + q;
    for u in 0..r {
        for v in 0..q {
            let mut val = vec![false; ninp + bin.len()];
            val[u] = true;
            val[r + v] = true;
            for (g, &(op, a, b)) in bin.iter().enumerate() {
                assert!(a < ninp + g && b < ninp + g);
                val[ninp + g] = match op {
                    0 => val[a] && val[b],
                    1 => val[a] || val[b],
                    2 => {
                        assert!(allow_not);
                        !val[a]
                    }
                    _ => unreachable!(),
                };
            }
            if *val.last().unwrap() != (target >> (u * q + v) & 1 == 1) {
                return false;
            }
        }
    }
    true
}

fn fmt_circ(n: usize, q: usize, bin: &[(u8, usize, usize)]) -> String {
    let ninp = n + q;
    let name = |j: usize| -> String {
        if j < n {
            format!("x{}", j)
        } else if j < ninp {
            format!("y{}", j - n)
        } else {
            format!("g{}", j - ninp)
        }
    };
    bin.iter()
        .enumerate()
        .map(|(g, &(op, a, b))| match op {
            0 => format!("g{}=AND({},{})", g, name(a), name(b)),
            1 => format!("g{}=OR({},{})", g, name(a), name(b)),
            _ => format!("g{}=NOT({})", g, name(a)),
        })
        .collect::<Vec<_>>()
        .join(";")
}

struct Res {
    exact: bool,
    lb: usize,
    found: Option<Vec<(u8, usize, usize)>>,
    nodes: u64,
    secs: f64,
}

fn solve(n: usize, target: u64, allow_not: bool, k_start: usize, limit: f64, verbose: bool) -> Res {
    solve_rq(n, n, target, allow_not, k_start, limit, verbose)
}

// on/off switch: NAME=0 (or NONAME set) turns it off, NAME=1 on, unset gives the default
fn flag_on(name: &str, default: bool) -> bool {
    if std::env::var(format!("NO{}", name)).is_ok() {
        return false;
    }
    match std::env::var(name) {
        Ok(v) => v != "0",
        Err(_) => default,
    }
}

fn env_or<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(d)
}

// one level k: returns (found gates in order or None, timed_out, nodes)
fn run_level(s: &mut S, r: usize, q: usize, k: usize, threads: usize, verbose: bool) -> (Option<Vec<Gate>>, bool, u64) {
    s.k = k;
    s.reset_root(r, q);
    s.timed_out = false;
    s.abort.store(false, Ordering::Relaxed);
    if threads <= 1 {
        let n0 = s.nodes;
        let ok = s.dfs(0, 0);
        if let Some(cm) = &s.cmeas {
            let c = cm.lock().unwrap();
            eprintln!("CMEAS k={} tot {:?} rep {:?} distinct {:?}", k, c.tot, c.rep, c.sets.iter().map(|x| x.len()).collect::<Vec<_>>());
        }
        if ok {
            let mut g = s.gates.clone();
            g.reverse();
            return (Some(g), false, s.nodes - n0);
        }
        return (None, s.timed_out, s.nodes - n0);
    }
    // Collect job prefixes, one level deeper at a time, until there are enough of them. Each level
    // expands only the prefixes of the level before (replay + dfs with split_depth one deeper), so
    // every node above the jobs is searched and counted once. (Before round 5 every level restarted
    // from the root: the shallow nodes were searched and counted again for each extra level, which
    // added up to 6 % nodes with 8+ threads on the symmetric 5x5 grids.)
    let target_jobs: usize = env_or("JOBS_PER_THREAD", 4usize) * threads;
    let n0 = s.nodes;
    let mut jobs: Vec<Job> = vec![Vec::new()];
    let mut d = 0;
    while jobs.len() < target_jobs && d + 1 < k {
        let mut next: Vec<Job> = Vec::new();
        for pre in &jobs {
            s.reset_root(r, q);
            let used = s.replay(pre);
            s.split_depth = pre.len() + 1;
            s.jobs.clear();
            let ok = s.dfs(pre.len(), used);
            s.split_depth = usize::MAX;
            if ok {
                let mut g: Vec<Gate> = pre.iter().map(|(o, a)| Gate { op: *o, args: a.iter().map(|&x| x as u16).collect() }).collect();
                let mut tail = s.gates.clone();
                tail.reverse();
                g.extend(tail);
                s.jobs.clear();
                return (Some(g), false, s.nodes - n0);
            }
            if s.timed_out {
                s.jobs.clear();
                return (None, true, s.nodes - n0);
            }
            next.append(&mut s.jobs);
        }
        jobs = next;
        d += 1;
        if jobs.is_empty() {
            return (None, false, s.nodes - n0);
        }
    }
    s.reset_root(r, q);
    // Shared stack of job prefixes. A job that exceeds JOB_NODES nodes is stopped and
    // replaced by its children (prefixes one gate longer), so big subtrees are split
    // dynamically and the threads stay busy until the end.
    let shared = Arc::new(Shared { queue: Mutex::new((jobs.into_iter().rev().collect(), 0)), idle: std::sync::atomic::AtomicUsize::new(0) });
    let queue = &shared.queue;
    let job_nodes: u64 = env_or("JOB_NODES", 0u64); // 0: no abort-and-split (work donation is used)
    let don_depth: usize = env_or("DONATE_DEPTH", 3usize);
    let nodes = AtomicU64::new(0);
    let nsplit = AtomicU64::new(0);
    let tout = AtomicBool::new(false);
    let found: Mutex<Option<Vec<Gate>>> = Mutex::new(None);
    let stats: Mutex<Vec<Stats>> = Mutex::new(Vec::new());
    let mut root = s.clone();
    root.share = Some(shared.clone());
    let joblog = std::env::var("JOBLOG").is_ok();
    let t_start = Instant::now();
    std::thread::scope(|sc| {
        for _ in 0..threads {
            let (queue, nodes, nsplit, tout, found, stats, root, shared) = (queue, &nodes, &nsplit, &tout, &found, &stats, &root, &shared);
            sc.spawn(move || {
                let mut w = root.clone();
                w.stats = Stats::default();
                let finish = |pre: &Job, w: &S| {
                    let mut g: Vec<Gate> = pre.iter().map(|(o, a)| Gate { op: *o, args: a.iter().map(|&x| x as u16).collect() }).collect();
                    let mut tail = w.gates.clone();
                    tail.reverse();
                    g.extend(tail);
                    let mut f = found.lock().unwrap();
                    if f.is_none() {
                        *f = Some(g);
                    }
                    w.abort.store(true, Ordering::Relaxed);
                };
                loop {
                    let pre = {
                        let mut g = queue.lock().unwrap();
                        if let Some(j) = g.0.pop() {
                            g.1 += 1;
                            Some(j)
                        } else if g.1 == 0 {
                            None
                        } else {
                            drop(g);
                            if w.abort.load(Ordering::Relaxed) {
                                break;
                            }
                            shared.idle.fetch_add(1, Ordering::Relaxed);
                            std::thread::sleep(Duration::from_micros(200));
                            shared.idle.fetch_sub(1, Ordering::Relaxed);
                            continue;
                        }
                    };
                    let pre = match pre {
                        Some(p) => p,
                        None => break,
                    };
                    let done = |queue: &Mutex<(Vec<Job>, usize)>, ch: Vec<Job>| {
                        let mut g = queue.lock().unwrap();
                        for c in ch.into_iter().rev() {
                            g.0.push(c);
                        }
                        g.1 -= 1;
                    };
                    if w.abort.load(Ordering::Relaxed) {
                        done(queue, Vec::new());
                        break;
                    }
                    w.reset_root(r, q);
                    let used = w.replay(&pre);
                    let tj = Instant::now();
                    w.job_limit = if job_nodes > 0 && pre.len() + 2 < k { w.nodes + job_nodes } else { u64::MAX };
                    w.don_lo = pre.len() + 1;
                    w.don_hi = pre.len() + don_depth;
                    let n_before = w.nodes;
                    let ok = w.dfs(pre.len(), used);
                    w.job_limit = u64::MAX;
                    if joblog {
                        eprintln!("JOB\t{}\t{}\t{:.6}\t{}\t{}\t{:.6}", k, pre.len(), tj.elapsed().as_secs_f64(), w.nodes - n_before, w.job_abort as u8, t_start.elapsed().as_secs_f64());
                    }
                    if ok {
                        finish(&pre, &w);
                        done(queue, Vec::new());
                        break;
                    }
                    if w.job_abort {
                        // split: collect the children of this prefix (the state is back at the prefix)
                        w.job_abort = false;
                        w.timed_out = false;
                        w.split_depth = pre.len() + 1;
                        w.jobs.clear();
                        let ok2 = w.dfs(pre.len(), used);
                        w.split_depth = usize::MAX;
                        if ok2 {
                            finish(&pre, &w);
                            done(queue, Vec::new());
                            break;
                        }
                        let ch = std::mem::take(&mut w.jobs);
                        nsplit.fetch_add(1, Ordering::Relaxed);
                        done(queue, ch);
                        if w.timed_out {
                            if !w.abort.load(Ordering::Relaxed) || Instant::now() > w.deadline {
                                tout.store(true, Ordering::Relaxed);
                            }
                            w.abort.store(true, Ordering::Relaxed);
                            break;
                        }
                        continue;
                    }
                    if w.timed_out {
                        if !w.abort.load(Ordering::Relaxed) || Instant::now() > w.deadline {
                            tout.store(true, Ordering::Relaxed);
                        }
                        w.abort.store(true, Ordering::Relaxed);
                        done(queue, Vec::new());
                        break;
                    }
                    done(queue, Vec::new());
                }
                nodes.fetch_add(w.nodes - root.nodes, Ordering::Relaxed);
                stats.lock().unwrap().push(w.stats.clone());
            });
        }
    });
    if verbose {
        eprintln!("    job splits {}", nsplit.load(Ordering::Relaxed));
    }
    drop(shared);
    for st in stats.into_inner().unwrap() {
        merge_stats(&mut s.stats, &st);
    }
    let nd = nodes.load(Ordering::Relaxed);
    s.nodes += nd;
    let f = found.into_inner().unwrap();
    let to = f.is_none() && tout.load(Ordering::Relaxed);
    s.timed_out = to;
    (f, to, s.nodes - n0)
}

fn merge_stats(a: &mut Stats, b: &Stats) {
    a.info_calls += b.info_calls;
    a.info_cyc += b.info_cyc;
    a.ucalls += b.ucalls;
    a.usteps += b.usteps;
    a.ugive += b.ugive;
    a.mono_ok += b.mono_ok;
    a.fun_fail += b.fun_fail;
    a.unate_fail += b.unate_fail;
    a.info_pass += b.info_pass;
    a.places += b.places;
    a.comp_fail += b.comp_fail;
    a.f4_prune += b.f4_prune;
    a.f5_prune += b.f5_prune;
    a.sym_prune += b.sym_prune;
    a.f7_prune += b.f7_prune;
    a.q_prune += b.q_prune;
    a.donated += b.donated;
    a.f8_prune += b.f8_prune;
    a.f9_prune += b.f9_prune;
    a.f10_prune += b.f10_prune;
    a.pi_prune += b.pi_prune;
    a.pn_prune += b.pn_prune;
    a.nm_prune += b.nm_prune;
    a.pf_prune += b.pf_prune;
    a.ro_prune += b.ro_prune;
    a.ro_calls += b.ro_calls;
    a.ro_skip += b.ro_skip;
    a.ro_cyc += b.ro_cyc;
    a.ro1_calls += b.ro1_calls;
    a.ro1_prune += b.ro1_prune;
    for i in 0..4 { a.ro_cnt[i] += b.ro_cnt[i]; }
    a.ro2_calls += b.ro2_calls;
    a.ro2_prune += b.ro2_prune;
    a.ro2_core += b.ro2_core;
    for i in 0..5 {
        a.ro2_why[i] += b.ro2_why[i];
    }
    a.ron_calls += b.ron_calls;
    a.ro2n_calls += b.ro2n_calls;
    a.ro3_calls += b.ro3_calls;
    a.ro3_prune += b.ro3_prune;
    a.ron_pass += b.ron_pass;
    a.ro1_why[0] += b.ro1_why[0];
    a.ro1_why[1] += b.ro1_why[1];
    for i in 0..32 { a.xs[i] += b.xs[i]; }
    a.rns_cut += b.rns_cut;
    a.fo_calls += b.fo_calls;
    a.fo_prune += b.fo_prune;
    a.tt_rep[0] += b.tt_rep[0];
    a.tt_rep[1] += b.tt_rep[1];
    for i in 0..5 {
        for j in 0..6 {
            a.gx_out[i][j] += b.gx_out[i][j];
        }
    }
    a.not_info[0] += b.not_info[0];
    a.not_info[1] += b.not_info[1];
    for i in 0..8 {
        a.f11_prune[i] += b.f11_prune[i];
        a.f11_nonred[i] += b.f11_nonred[i];
    }
    for i in 0..8 { a.node_slack[i] += b.node_slack[i]; a.cand_slack[i] += b.cand_slack[i]; a.leaf_slack[i] += b.leaf_slack[i]; for j in 0..8 { a.trans_slack[i][j] += b.trans_slack[i][j]; } }
    for i in 0..8 { a.by_s[i][0] += b.by_s[i][0]; a.by_s[i][1] += b.by_s[i][1]; }
    if a.depth_nodes.len() < b.depth_nodes.len() {
        a.depth_nodes.resize(b.depth_nodes.len(), 0);
    }
    for (i, &x) in b.depth_nodes.iter().enumerate() {
        a.depth_nodes[i] += x;
    }
}

fn permutations(n: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut p: Vec<usize> = (0..n).collect();
    fn rec(k: usize, p: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if k == p.len() {
            out.push(p.clone());
            return;
        }
        for i in k..p.len() {
            p.swap(k, i);
            rec(k + 1, p, out);
            p.swap(k, i);
        }
    }
    rec(0, &mut p, &mut out);
    out
}

// cell permutations mu (bit u*q+v -> mu) induced by row/column permutations (and, for a
// square grid, transposition) that fix the target; the identity is left out.
// Such a mu maps input tables to input tables, so it maps circuits to circuits.
fn automorphisms(r: usize, q: usize, target: u64) -> Vec<[u8; 64]> {
    let fact = |n: usize| (1..=n).product::<usize>();
    if fact(r) * fact(q) > 5_000_000 {
        return Vec::new();
    }
    let pr = permutations(r);
    let pc = permutations(q);
    let bit = |u: usize, v: usize| target >> (u * q + v) & 1;
    let mut out = Vec::new();
    for tr in 0..(if r == q { 2 } else { 1 }) {
        for p in &pr {
            // quick filter: the row u must map to a row (or column) with the same number of ones
            for sp in &pc {
                let img = |u: usize, v: usize| if tr == 0 { (p[u], sp[v]) } else { (sp[v], p[u]) };
                let mut ok = true;
                'c: for u in 0..r {
                    for v in 0..q {
                        let (a, b) = img(u, v);
                        if bit(a, b) != bit(u, v) {
                            ok = false;
                            break 'c;
                        }
                    }
                }
                if !ok {
                    continue;
                }
                let ident = tr == 0 && p.iter().enumerate().all(|(i, &x)| i == x) && sp.iter().enumerate().all(|(i, &x)| i == x);
                if ident {
                    continue;
                }
                let mut mu = [0u8; 64];
                for u in 0..r {
                    for v in 0..q {
                        let (a, b) = img(u, v);
                        mu[u * q + v] = (a * q + b) as u8;
                    }
                }
                out.push(mu);
            }
        }
    }
    out
}

// Constant targets (the search's normal form excludes constant node tables, so it would deepen
// forever). On the promise "exactly one x_u and one y_v is 1":
//  - 0: AND(x0, x1) (or AND(y0, y1)) = 0 with one gate; no input is constant 0, so c = m = 1.
//    (1x1 grid: c = 1 via NOT(x0); m: no monotone circuit, reported as not exact.)
//  - all-ones: OR of all rows (or all columns), cost min(r, q) - 1 (fan-in gates cost operands - 1;
//    a monotone circuit must read all x or all y, else some cell sees only zeros, so m = min(r, q) - 1).
//    With NOT: x0 OR NOT(x0) costs 2, and one gate cannot be constant 1 unless min(r, q) = 2, so
//    c = min(m, 2). If r = 1 or q = 1 an input is already constant 1 (cost 0, empty circuit).
fn const_res(r: usize, q: usize, target: u64, allow_not: bool) -> Option<Res> {
    let mask = if r * q == 64 { !0 } else { (1u64 << (r * q)) - 1 };
    let t = target & mask;
    if t != 0 && t != mask {
        return None;
    }
    let ninp = r + q;
    let mk = |bin: Vec<(u8, usize, usize)>| -> Res {
        assert!(verify(r, q, t, &bin, allow_not), "constant-target circuit check failed");
        Res { exact: true, lb: bin.len(), found: Some(bin), nodes: 0, secs: 0.0 }
    };
    if t == 0 {
        if r >= 2 {
            return Some(mk(vec![(0, 0, 1)]));
        }
        if q >= 2 {
            return Some(mk(vec![(0, r, r + 1)]));
        }
        if allow_not {
            return Some(mk(vec![(2, 0, 0)]));
        }
        return Some(Res { exact: false, lb: 1, found: None, nodes: 0, secs: 0.0 });
    }
    let mn = r.min(q);
    if mn == 1 {
        // an input is constant 1 (r = 1: x0; q = 1: y0)
        return Some(Res { exact: true, lb: 0, found: Some(Vec::new()), nodes: 0, secs: 0.0 });
    }
    if allow_not && mn > 2 {
        return Some(mk(vec![(2, 0, 0), (1, 0, ninp)]));
    }
    // OR chain over the rows (r <= q) or the columns
    let (base, cnt) = if r <= q { (0, r) } else { (r, q) };
    let mut bin = vec![(1u8, base, base + 1)];
    for i in 2..cnt {
        bin.push((1, ninp + bin.len() - 1, base + i));
    }
    Some(mk(bin))
}

fn solve_rq(r: usize, q: usize, target: u64, allow_not: bool, k_start: usize, limit: f64, verbose: bool) -> Res {
    if let Some(res) = const_res(r, q, target, allow_not) {
        return res;
    }
    let n = r;
    let ninp = r + q;
    let mask = if r * q == 64 { !0 } else { (1u64 << (r * q)) - 1 };
    let rows: Vec<u64> = (0..r).map(|u| (target >> (u * q)) & ((1u64 << q) - 1)).collect();
    let cols: Vec<u64> = (0..q)
        .map(|v| {
            let mut c = 0u64;
            for u in 0..r {
                c |= (target >> (u * q + v) & 1) << u;
            }
            c
        })
        .collect();
    let (allow_x, gx, allow_y, gy);
    if allow_not {
        allow_x = (1u32 << r) - 1;
        allow_y = (1u32 << q) - 1;
        gx = (0..r).map(|u| rows.iter().filter(|&&rr| rr == rows[u]).count()).max().unwrap() as u32;
        gy = (0..q).map(|v| cols.iter().filter(|&&rr| rr == cols[v]).count()).max().unwrap() as u32;
    } else {
        let mut ax = 0u32;
        for u in 0..r {
            if rows.iter().all(|&rr| rows[u] & !rr == 0) {
                ax |= 1 << u;
            }
        }
        let mut ay = 0u32;
        for v in 0..q {
            if cols.iter().all(|&c| cols[v] & !c == 0) {
                ay |= 1 << v;
            }
        }
        allow_x = ax;
        allow_y = ay;
        gx = ax.count_ones();
        gy = ay.count_ones();
    }
    let threads: usize = env_or("THREADS", 1usize).max(1);
    let start = Instant::now();
    let mut s = S {
        n,
        ninp,
        mask,
        target,
        allow_not,
        k: 0,
        nn: ninp,
        tab: [0; MAXN],
        op: [3; MAXN],
        reads: [0; MAXN],
        same1: [false; MAXN],
        gates: Vec::new(),
        ux: (1u32 << r) - 1,
        uy: (1u32 << q) - 1,
        allow_x,
        gx,
        allow_y,
        gy,
        nodes: 0,
        pslack: Vec::new(),
        tt_meas: if std::env::var("TTMEAS").is_ok() { Some((Default::default(), Default::default())) } else { None },
        cmeas: if std::env::var("CMEAS").is_ok() { Some(Default::default()) } else { None },
        ro_fast: flag_on("RF", true),
        ro_or: Vec::new(),
        ro_pool: Vec::new(),
        ro_ents: Vec::new(),
        ro_trip: Vec::new(),
        ro_tripk: Vec::new(),
        rn_pool: Vec::new(),
        rn_ents: Vec::new(),
        rn_keys: Vec::new(),
        deadline: start + Duration::from_secs_f64(limit),
        timed_out: false,
        sel: Vec::new(),
        dop: Vec::new(),
        npairs: 0,
        no: 0,
        nq: 0,
        nw: W,
        dfull: [0; W],
        up: vec![[0; W]; MAXN],
        fun: vec![[0; W]; MAXN],
        dn: vec![[0; W]; MAXN],
        rin: vec![[0; W]; MAXN],
        cin: vec![[0; W]; MAXN],
        orin: [vec![[0; W]; MAXN], vec![[0; W]; MAXN]],
        ocin: [vec![[0; W]; MAXN], vec![[0; W]; MAXN]],
        gxb: flag_on("GXB", true),
        ck2: flag_on("CK2", true),
        mnn: 0,
        upm: vec![0; 64 * W],
        dnm: vec![0; 64 * W],
        use_unate: std::env::var("NOUNATE").is_err(),
        info_max: env_or("INFOMAX", if flag_on("F11", true) { 4i32 } else { 3i32 }),
        ucap: env_or("UCAP", 20000u32),
        use_f4: std::env::var("NOF4").is_err(),
        use_f5: std::env::var("F5").is_ok(),
        f5_uf: std::env::var("NOF5UF").is_err(),
        use_f7: std::env::var("NOF7").is_err(),
        use_q: std::env::var("NOQ").is_err(),
        use_f8: std::env::var("F8").is_ok(),
        use_f9: std::env::var("F9").is_ok(),
        use_f10: std::env::var("F10").is_ok(),
        use_f11: flag_on("F11", true),
        umrv: std::env::var("UMRV").ok().and_then(|v| v.parse().ok()).unwrap_or(1),
        f11_max: env_or("F11MAX", 4i32).clamp(0, 7),
        umax_s: env_or("UMAXS", 99i32),
        ubound: flag_on("U1", true),
        use_nb: flag_on("NB", true),
        use_pn: flag_on("PN", true),
        use_dm: flag_on("DM", true),
        use_ro: flag_on("RO", true),
        order: env_or("ORDER", 0u8),
        ro_ign: std::env::var("ROIGN").is_ok(),
        use_ro1: flag_on("RO1", true) && flag_on("RO", true),
        use_ro2: flag_on("RO2", true) && flag_on("RO", true),
        use_ron: flag_on("RON", true) && flag_on("RO", true),
        use_ro2n: flag_on("RO2N", true) && flag_on("RO", true),
        use_ro3: flag_on("RO3", true) && flag_on("RO", true),
        ro3_max: env_or("RO3MAX", 64usize),
        don_minslack: env_or("DON_MINSLACK", 2i32),
        nr_cap: i32::MAX,
        pass_b: false,
        ro_max: env_or("ROMAX", 16usize).min(16),
        use_pf: flag_on("PF", false),
        ones_idx: Vec::new(),
        zeros_idx: Vec::new(),
        syms: Vec::new(),
        nis: Vec::new(),
        job_limit: u64::MAX,
        job_abort: false,
        share: None,
        don_lo: usize::MAX,
        don_hi: 0,
        stab: Vec::new(),
        cellpairs: vec![[0; W]; 64],
        split_depth: usize::MAX,
        jobs: Vec::new(),
        abort: Arc::new(AtomicBool::new(false)),
        stats: Stats::default(),
        prof: std::env::var("PROF").is_ok(),
        xst: std::env::var("XST").is_ok(),
        use_iv: flag_on("IV", false),
        iv_maxm: env_or("IVMAXM", 16usize),
        use_fo: flag_on("FO", false),
        nbx: flag_on("NBX", true),
        ro_first: flag_on("ROF", true),
        fo_min: env_or("FOMIN", 0i32),
        mv_on: false,
        mv_leaf: usize::MAX,
        mv_list: Vec::new(),
        mv_sep: [0; W],
        ro_ran: false,
        ro_last_lid: [0; 32],
        ro_last_m: 0,
        ro_excl: 0,
        ro_free: 0,
        use_rns: flag_on("RNS", true),
        ivt: [IvTab::default(), IvTab::default()],
        ocell: [0; 64],
        zcell: [0; 64],
    };
    let ones = target.count_ones() as usize;
    let zeros = r * q - ones;
    s.npairs = ones * zeros;
    s.no = ones as usize;
    s.nq = zeros as usize;
    s.nw = s.npairs.div_ceil(64).max(1);
    {
        // pairs (p,q) (p a one-cell, q a zero-cell; index ip*nq+iq) that involve cell c
        let mut ip = 0;
        let mut ones_idx = vec![usize::MAX; 64];
        let mut zeros_idx = vec![usize::MAX; 64];
        let (mut no, mut nz) = (0, 0);
        for c in 0..r * q {
            if target >> c & 1 == 1 { ones_idx[c] = no; no += 1; } else { zeros_idx[c] = nz; nz += 1; }
        }
        let _ = &mut ip;
        for c in 0..r * q {
            let mut m = [0u64; W];
            if ones_idx[c] != usize::MAX {
                for iq in 0..nz { let b = ones_idx[c] * nz + iq; m[b / 64] |= 1 << (b % 64); }
            } else {
                for i1 in 0..no { let b = i1 * nz + zeros_idx[c]; m[b / 64] |= 1 << (b % 64); }
            }
            s.cellpairs[c] = m;
        }
        for c in 0..r * q {
            if ones_idx[c] != usize::MAX { s.ocell[ones_idx[c]] = 1u64 << c; } else { s.zcell[zeros_idx[c]] = 1u64 << c; }
        }
        s.ones_idx = ones_idx;
        s.zeros_idx = zeros_idx;
    }
    assert!(s.npairs <= 64 * W);
    for i in 0..s.npairs {
        s.dfull[i / 64] |= 1 << (i % 64);
    }
    for u in 0..r {
        s.tab[u] = row_mask_rq(r, q, u);
    }
    for v in 0..q {
        s.tab[r + v] = col_mask_rq(r, q, v);
    }
    for j in 0..ninp {
        s.set_cover(j);
    }
    s.ensure_masks();
    if std::env::var("NOSYM").is_err() {
        s.syms = automorphisms(r, q, target);
        s.stab = vec![(0..s.syms.len() as u16).collect()];
        if verbose {
            eprintln!("    automorphisms (non-identity): {}", s.syms.len());
        }
    }
    let comps0 = s.needed(s.ux, s.uy) as usize;
    let mut k = k_start.max(comps0.saturating_sub(1)).max(1);
    let kmax: usize = env_or("KMAX", 1000usize);
    loop {
        assert!(k < 60);
        if k > kmax {
            return Res { exact: false, lb: k, found: None, nodes: s.nodes, secs: start.elapsed().as_secs_f64() };
        }
        let t0 = Instant::now();
        let (f, to, nd) = run_level(&mut s, r, q, k, threads, verbose);
        if verbose {
            let st = &s.stats;
            eprintln!(
                "    info calls {} (mono ok {}, fun fail {}, unate fail {}, pass {}) ucover calls {} steps {} giveups {} donated {} places {} compfail {} f4prune {} f5prune {} symprune {} f7prune {} qprune {} f8prune {} f9prune {} f10prune {} piprune {} pnprune {} nmprune {} pfprune {} gx_out {:?} not_info {:?} f11prune {:?} (nonred {:?}) info_Gcyc {:.2} depth_nodes {:?} by_s {:?} ro calls {} prune {} ro1 {} {} ro2 {} {} {} why {:?} ro1why {:?} ron {} {} ro2n {} ro3 {} {} skip {} cyc {:.3}e9 cnt {:?} tt_rep {:?} node_slack {:?} cand_slack {:?} leaf_slack {:?} trans_slack {:?} xs {:?} rns_cut {} fo {} {}",
                st.info_calls, st.mono_ok, st.fun_fail, st.unate_fail, st.info_pass, st.ucalls, st.usteps, st.ugive, st.donated, st.places, st.comp_fail, st.f4_prune, st.f5_prune, st.sym_prune, st.f7_prune, st.q_prune, st.f8_prune, st.f9_prune, st.f10_prune, st.pi_prune, st.pn_prune, st.nm_prune, st.pf_prune, st.gx_out, st.not_info, st.f11_prune, st.f11_nonred,
                st.info_cyc as f64 / 1e9, st.depth_nodes, st.by_s, st.ro_calls, st.ro_prune, st.ro1_calls, st.ro1_prune, st.ro2_calls, st.ro2_prune, st.ro2_core, st.ro2_why, st.ro1_why, st.ron_calls, st.ron_pass, st.ro2n_calls, st.ro3_calls, st.ro3_prune, st.ro_skip, st.ro_cyc as f64 / 1e9, st.ro_cnt, st.tt_rep, st.node_slack, st.cand_slack, st.leaf_slack, st.trans_slack, st.xs, st.rns_cut, st.fo_calls, st.fo_prune
            );
            eprintln!(
                "  {} k={} -> {} ({:.2}s, {} nodes)",
                if allow_not { "c" } else { "m" },
                k,
                if f.is_some() { "SAT" } else if to { "TIMEOUT" } else { "UNSAT" },
                t0.elapsed().as_secs_f64(),
                nd
            );
        }
        if let Some(g) = f {
            let bin = to_binary(ninp, &g);
            assert_eq!(bin.len(), k);
            assert!(verify(r, q, target, &bin, allow_not), "verification failed");
            return Res { exact: true, lb: k, found: Some(bin), nodes: s.nodes, secs: start.elapsed().as_secs_f64() };
        }
        if to {
            let secs = start.elapsed().as_secs_f64();
            let ublim: f64 = env_or("UBLIM", 30.0f64);
            let mut found = None;
            for kk in k + 1..if ublim > 0.0 { k + 7 } else { k + 1 } {
                s.deadline = Instant::now() + Duration::from_secs_f64(ublim);
                let (f, to2, _) = run_level(&mut s, r, q, kk, threads, false);
                if verbose {
                    eprintln!("  ub search k={} -> {}", kk, if f.is_some() { "SAT" } else if to2 { "TIMEOUT" } else { "UNSAT" });
                }
                if let Some(g) = f {
                    let bin = to_binary(ninp, &g);
                    assert_eq!(bin.len(), kk);
                    assert!(verify(r, q, target, &bin, allow_not), "verification failed");
                    found = Some(bin);
                    break;
                }
            }
            return Res { exact: false, lb: k, found, nodes: s.nodes, secs };
        }
        k += 1;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let verbose = std::env::var("VERBOSE").is_ok();
    match args[1].as_str() {
        "perm" | "grid" => {
            let (n, target, label, rest) = if args[1] == "perm" {
                let t: Vec<usize> = args[2].split(',').map(|x| x.parse().unwrap()).collect();
                (t.len(), threshold_grid(&t), args[2].clone(), 3)
            } else {
                let n: usize = args[2].parse().unwrap();
                (n, u64::from_str_radix(&args[3], 16).unwrap(), args[3].clone(), 4)
            };
            let lc: f64 = args[rest].parse().unwrap();
            let lm: f64 = args[rest + 1].parse().unwrap();
            let mstart: usize = args.get(rest + 2).map(|x| x.parse().unwrap()).unwrap_or(0);
            let rc = solve(n, target, true, 0, lc, verbose);
            let fmtv = |r: &Res| -> String {
                match (&r.found, r.exact) {
                    (Some(g), true) => format!("{}", g.len()),
                    (Some(g), false) => format!("{}..{}", r.lb, g.len()),
                    (None, _) => format!("{}..?", r.lb),
                }
            };
            let cstr = fmtv(&rc);
            let rm = solve(n, target, false, rc.lb.max(mstart), lm, verbose);
            let mstr = fmtv(&rm);
            println!(
                "RESULT\t{}\t{}\tc={}\tm={}\ttc={:.2}\ttm={:.2}\tnc={}\tnm={}\tCC={}\tMC={}",
                n,
                label,
                cstr,
                mstr,
                rc.secs,
                rm.secs,
                rc.nodes,
                rm.nodes,
                rc.found.as_ref().map(|g| fmt_circ(n, n, g)).unwrap_or("-".into()),
                rm.found.as_ref().map(|g| fmt_circ(n, n, g)).unwrap_or("-".into()),
            );
        }
        "gc" | "gm" => {
            let n: usize = args[2].parse().unwrap();
            let target = u64::from_str_radix(&args[3], 16).unwrap();
            let lim: f64 = args[4].parse().unwrap();
            let ks: usize = args[5].parse().unwrap();
            let r = solve(n, target, args[1] == "gc", ks, lim, verbose);
            println!(
                "ONE\t{}\t{}\t{}\t{}\tlb={}\t{}\t{:.2}\t{}\t{}",
                args[1], n, args[3],
                if r.exact { "exact" } else { "timeout" },
                r.lb,
                r.found.as_ref().map(|g| g.len().to_string()).unwrap_or("?".into()),
                r.secs, r.nodes,
                r.found.as_ref().map(|g| fmt_circ(n, n, g)).unwrap_or("-".into()),
            );
        }
        "gcr" | "gmr" => {
            let r: usize = args[2].parse().unwrap();
            let q: usize = args[3].parse().unwrap();
            let target = u64::from_str_radix(&args[4], 16).unwrap();
            let lim: f64 = args[5].parse().unwrap();
            let ks: usize = args[6].parse().unwrap();
            let res = solve_rq(r, q, target, args[1] == "gcr", ks, lim, verbose);
            println!(
                "ONE\t{}\t{}x{}\t{}\t{}\tlb={}\t{}\t{:.2}\t{}\t{}",
                args[1], r, q, args[4],
                if res.exact { "exact" } else { "timeout" },
                res.lb,
                res.found.as_ref().map(|g| g.len().to_string()).unwrap_or("?".into()),
                res.secs, res.nodes,
                res.found.as_ref().map(|g| fmt_circ(r, q, g)).unwrap_or("-".into()),
            );
        }
        "batch" => {
            // exact batch <limit>: stdin lines "r q hex", prints "r q hex c m" (exact values or lb..?)
            use std::io::BufRead;
            let lim: f64 = args[2].parse().unwrap();
            for line in std::io::stdin().lock().lines() {
                let line = line.unwrap();
                let f: Vec<&str> = line.split_whitespace().collect();
                if f.len() < 3 {
                    continue;
                }
                let (r, q): (usize, usize) = (f[0].parse().unwrap(), f[1].parse().unwrap());
                let target = u64::from_str_radix(f[2], 16).unwrap();
                let rc = solve_rq(r, q, target, true, 0, lim, false);
                let rm = solve_rq(r, q, target, false, rc.lb, lim, false);
                let v = |x: &Res| if x.exact { x.lb.to_string() } else { format!("{}..?", x.lb) };
                println!("{} {} {} {} {}", r, q, f[2], v(&rc), v(&rm));
            }
        }
        "c" | "m" => {
            let t: Vec<usize> = args[2].split(',').map(|x| x.parse().unwrap()).collect();
            let n = t.len();
            let target = threshold_grid(&t);
            let lim: f64 = args[3].parse().unwrap();
            let ks: usize = args[4].parse().unwrap();
            let r = solve(n, target, args[1] == "c", ks, lim, verbose);
            println!(
                "ONE\t{}\t{}\t{}\t{}\t{}\t{:.2}\t{}",
                args[1],
                n,
                args[2],
                if r.exact { "exact" } else { "timeout" },
                match &r.found {
                    Some(g) if r.exact => format!("{}", g.len()),
                    Some(g) => format!("{}..{}", r.lb, g.len()),
                    None => format!("{}..?", r.lb),
                },
                r.secs,
                r.found.as_ref().map(|g| fmt_circ(n, n, g)).unwrap_or("-".into())
            );
        }
        "all3" => {
            let n = 3;
            let mut hist = std::collections::BTreeMap::new();
            let mut cs = vec![0usize; 512];
            for target in 1u64..511 {
                if (0..n).any(|u| row_mask(n, u) == target || col_mask(n, u) == target) {
                    continue;
                }
                let rc = solve(n, target, true, 0, 60.0, false);
                let rm = solve(n, target, false, rc.lb, 60.0, false);
                let c = rc.found.unwrap().len();
                let m = rm.found.unwrap().len();
                cs[target as usize] = c;
                *hist.entry((m - c) as i32).or_insert(0) += 1;
            }
            println!("n=3 all non-trivial grids: m-c histogram {:?}", hist);
            let mut ch = std::collections::BTreeMap::new();
            for t in 1..511 {
                if cs[t] > 0 {
                    *ch.entry(cs[t]).or_insert(0) += 1;
                }
            }
            println!("n=3 c histogram {:?}", ch);
        }
        _ => panic!("usage"),
    }
}
