// Exact circuit size on the "exactly one x and one y" promise.
// Truth tables: n*n-bit vectors, bit u*n+v = cell (u,v). x_u = node u (row u),
// y_v = node n+v (column v).  c: AND/OR/NOT, m: AND/OR; fan-in 2, every gate costs 1.
//
// We search circuits in a normal form with unbounded fan-in AND/OR gates of cost
// (fan-in - 1), NOT of cost 1, obtained from a minimal fan-in-2 circuit by merging
// every fan-out-1 gate into a reader of the same operation.  In a minimal circuit
// in this normal form:
//  (N1) an AND/OR operand that is a gate of the same operation has fan-out >= 2;
//  (N2) every operand of an AND/OR is irredundant (has a private 0/1 cell);
//  (N3) all node tables are distinct, non-constant, and the target appears only at
//       the output, which is the last gate; every gate is read (except the output);
//  (N4) canonical order: if gate i+1 does not read gate i then table(i) < table(i+1)
//       (valid by the greedy topological-order argument, tables being distinct).
// Lower bound: comps = #unread gates + #gates whose only read is by a same-op gate
//  + #inputs that must still be read. A gate of cost w lowers comps by at most w,
//  the final circuit has comps = 1, hence comps <= remaining cost + 1.
use std::time::{Duration, Instant};

const MAXN: usize = 96;

#[derive(Clone, Debug)]
struct Gate {
    op: u8, // 0 AND, 1 OR, 2 NOT
    args: Vec<u16>,
}

struct S {
    n: usize,
    ninp: usize,
    mask: u64,
    target: u64,
    allow_not: bool,
    k: usize,
    nn: usize, // number of nodes
    tab: [u64; MAXN],
    op: [u8; MAXN], // 3 = input
    reads: [u8; MAXN],
    same1: [bool; MAXN], // first reader has the same op
    gates: Vec<Gate>,
    ux: u32,
    uy: u32,
    allow_x: u32,
    gx: u32,
    allow_y: u32,
    gy: u32,
    nodes: u64,
    deadline: Instant,
    timed_out: bool,
    // scratch for subset enumeration, per depth
    sel: Vec<Vec<usize>>,
    // information pruning: pairs (p,q) with f(p)=1, f(q)=0
    pairs: Vec<(u8, u8)>,
    dfull: [u64; W],
    up: Vec<[u64; W]>,
    fun: Vec<[u64; W]>,
    dn: Vec<[u64; W]>,
    ucnt: u64,
    info_max: i32,
    use_unate: bool,
    // enumeration of all minimal normal-form circuits
    enumerate: bool,
    cap: usize,
    sols: Vec<Vec<Gate>>,
    stack: Vec<Gate>,
    capped: bool,
}

const W: usize = 6;

#[inline]
fn pext(x: u64, m: u64) -> u64 {
    #[cfg(all(target_arch = "x86_64", target_feature = "bmi2"))]
    {
        unsafe { std::arch::x86_64::_pext_u64(x, m) }
    }
    #[cfg(not(all(target_arch = "x86_64", target_feature = "bmi2")))]
    {
        let mut r = 0u64;
        let mut mm = m;
        let mut i = 0;
        while mm != 0 {
            let b = mm.trailing_zeros();
            r |= (x >> b & 1) << i;
            i += 1;
            mm &= mm - 1;
        }
        r
    }
}
static mut UCALLS: u64 = 0;
static mut USTEPS: u64 = 0;
static mut UGIVE: u64 = 0;

#[inline]
fn sub(a: &[u64; W], b: &[u64; W]) -> bool {
    // a subset of b
    (0..W).all(|i| a[i] & !b[i] == 0)
}

impl S {
    fn set_cover(&mut self, j: usize) {
        let t = self.tab[j];
        let notf = !self.target & self.mask;
        let nq = notf.count_ones() as usize;
        let zero_q = pext(!t, notf);
        let one_q = pext(t, notf);
        let mut up = [0u64; W];
        let mut fu = [0u64; W];
        let mut fcells = self.target;
        let mut ip = 0usize;
        while fcells != 0 {
            let p = fcells.trailing_zeros();
            fcells &= fcells - 1;
            let off = ip * nq;
            let (wi, bi) = (off / 64, off % 64);
            if t >> p & 1 == 1 {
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
        let mut d = [0u64; W];
        for i in 0..W {
            d[i] = fu[i] & !up[i];
        }
        self.dn[j] = d;
    }

    // unate cover: is there an orientation (+/-) of the nodes in `imask` (free) and of
    // at most `budget` further reads (another node with an orientation, or a second,
    // opposite orientation of a node) such that every pair is separated in the
    // oriented direction?  A read-once formula with NOTs is unate in each variable.
    #[allow(clippy::too_many_arguments)]
    fn ucover(&self, un: &[u64; W], imask: u128, pos: u128, neg: u128, budget: i32, steps: &mut u32) -> bool {
        *steps += 1;
        if *steps > 20000 {
            return true; // give up: no pruning
        }
        let mut e = None;
        for i in 0..W {
            if un[i] != 0 {
                e = Some((i, un[i].trailing_zeros()));
                break;
            }
        }
        let (wi, bi) = match e {
            None => return true,
            Some(x) => x,
        };
        // free choices first: orient an unoriented node of I
        for w in 0..self.nn {
            if self.fun[w][wi] >> bi & 1 == 0 {
                continue;
            }
            let bit = 1u128 << w;
            if imask & bit != 0 && (pos | neg) & bit == 0 {
                let isup = self.up[w][wi] >> bi & 1 == 1;
                let cov = if isup { &self.up[w] } else { &self.dn[w] };
                let mut nu = *un;
                for i in 0..W {
                    nu[i] &= !cov[i];
                }
                let (np, ng) = if isup { (pos | bit, neg) } else { (pos, neg | bit) };
                if self.ucover(&nu, imask, np, ng, budget, steps) {
                    return true;
                }
            }
        }
        if budget == 0 {
            return false;
        }
        for w in 0..self.nn {
            if self.fun[w][wi] >> bi & 1 == 0 {
                continue;
            }
            let bit = 1u128 << w;
            if imask & bit != 0 && (pos | neg) & bit == 0 {
                continue; // handled above
            }
            // an extra read of w in the needed direction
            let isup = self.up[w][wi] >> bi & 1 == 1;
            let cov = if isup { &self.up[w] } else { &self.dn[w] };
            let mut nu = *un;
            for i in 0..W {
                nu[i] &= !cov[i];
            }
            let (np, ng) = if isup { (pos | bit, neg) } else { (pos, neg | bit) };
            if self.ucover(&nu, imask, np, ng, budget - 1, steps) {
                return true;
            }
        }
        false
    }

    // can `un` be covered by at most k of the sets cov[cand[..]]?
    fn cover(&self, un: &[u64; W], cand: &[usize], cov: &[[u64; W]], k: i32) -> bool {
        let mut e = None;
        for i in 0..W {
            if un[i] != 0 {
                e = Some((i, un[i].trailing_zeros()));
                break;
            }
        }
        let (wi, bi) = match e {
            None => return true,
            Some(x) => x,
        };
        if k == 0 {
            return false;
        }
        for &z in cand {
            if cov[z][wi] >> bi & 1 == 1 {
                let mut nu = *un;
                for i in 0..W {
                    nu[i] &= !cov[z][i];
                }
                if self.cover(&nu, cand, cov, k - 1) {
                    return true;
                }
            }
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

    // necessary condition: the rest of the circuit reads, besides the current
    // components I, at most `slack` other nodes Z; with only AND/OR (m, or slack 0)
    // the target is a monotone function of I+Z, otherwise a function of I+Z.
    fn info_ok(&self, slack: i32) -> bool {
        if slack > self.info_max {
            return true;
        }
        let mut cu = [0u64; W];
        let mut cf = [0u64; W];
        let mut outside = [0usize; MAXN];
        let mut no = 0;
        for j in 0..self.nn {
            if self.in_info(j) {
                for i in 0..W {
                    cu[i] |= self.up[j][i];
                    cf[i] |= self.fun[j][i];
                }
            } else {
                outside[no] = j;
                no += 1;
            }
        }
        let mut um = [0u64; W];
        let mut uf = [0u64; W];
        for i in 0..W {
            um[i] = self.dfull[i] & !cu[i];
            uf[i] = self.dfull[i] & !cf[i];
        }
        // no NOT among the remaining gates: monotone in I + Z, |Z| <= slack
        if self.cover(&um, &outside[..no], &self.up, slack) {
            return true;
        }
        // at least one NOT: a function of I + Z, |Z| <= slack - 1 (cheap filter),
        // and moreover unate in all but slack-1 extra reads
        if !(self.allow_not && slack >= 1 && self.cover(&uf, &outside[..no], &self.fun, slack - 1)) {
            return false;
        }
        if !self.use_unate {
            return true;
        }
        let mut imask = 0u128;
        for j in 0..self.nn {
            if self.in_info(j) {
                imask |= 1u128 << j;
            }
        }
        let mut steps = 0u32;
        let r = self.ucover(&self.dfull, imask, 0, 0, slack - 1, &mut steps);
        unsafe {
            UCALLS += 1;
            USTEPS += steps as u64;
            if steps > 20000 {
                UGIVE += 1;
            }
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

    // does reading node j by a gate of op o lower comps (optimistic for inputs)?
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

    // place gate (op o, operands sel[depth]) with table t and cost w; recurse
    fn place(&mut self, depth: usize, used: usize, o: u8, t: u64, w: usize) -> bool {
        let r = self.k - used;
        let r2 = r - w;
        if r2 == 0 {
            if t != self.target {
                return false;
            }
        } else if t == self.target {
            return false;
        }
        if (t == 0 || t == self.mask) && t != self.target {
            return false;
        }
        // canonical order
        // (greedy order: each gate has the smallest table among the gates whose
        //  operands are all present, so it exceeds every gate placed after its
        //  last operand)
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
        let mut argbuf = [0usize; 40];
        let na = self.sel[depth].len();
        argbuf[..na].copy_from_slice(&self.sel[depth]);
        let args = &argbuf[..na];
        let (oux, ouy) = (self.ux, self.uy);
        let mut saved: [(u8, bool); 40] = [(0, false); 40];
        for (q, &a) in args.iter().enumerate() {
            if a < self.n {
                self.ux &= !(1 << a);
            } else if a < self.ninp {
                self.uy &= !(1 << (a - self.n));
            } else {
                saved[q] = (self.reads[a], self.same1[a]);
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
        if self.enumerate {
            self.stack.push(Gate { op: o, args: args.iter().map(|&a| a as u16).collect() });
        }
        let comps = self.comps();
        let mut ok = false;
        if comps <= (r2 + 1) as i32 && (r2 == 0 || {
            self.set_cover(g);
            self.info_ok(r2 as i32 + 1 - comps)
        }) {
            if r2 == 0 {
                ok = comps == 1;
                if ok && self.enumerate {
                    self.sols.push(self.stack.clone());
                    if self.sols.len() >= self.cap {
                        self.capped = true;
                        self.timed_out = true;
                    }
                    ok = false;
                }
            } else {
                ok = self.dfs(depth + 1, used + w);
            }
        }
        if ok {
            self.gates.push(Gate { op: o, args: args.iter().map(|&a| a as u16).collect() });
            return true;
        }
        self.nn -= 1;
        if self.enumerate {
            self.stack.pop();
        }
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

    // enumerate operand sets for an AND (o=0) / OR (o=1) gate
    #[allow(clippy::too_many_arguments)]
    fn subsets(&mut self, depth: usize, used: usize, o: u8, start: usize, part: u64, nonred: i32, slack: i32, rmax: usize) -> bool {
        let cnt = self.sel[depth].len();
        if cnt >= 2 {
            // irredundancy of all operands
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
            if ok && self.place(depth, used, o, part, cnt - 1) {
                return true;
            }
            if self.timed_out {
                return false;
            }
        }
        if cnt >= rmax + 1 {
            return false; // cost cnt-1 already uses all budget
        }
        for a in start..self.nn {
            let ta = self.tab[a];
            let np;
            if o == 0 {
                if cnt > 0 && ta & part == part {
                    continue; // redundant
                }
                np = part & ta;
                if np == 0 && self.target != 0 {
                    continue;
                }
            } else {
                if cnt > 0 && ta | part == part {
                    continue;
                }
                np = part | ta;
                if np == self.mask && self.target != self.mask {
                    continue;
                }
            }
            let nr = nonred + if self.reduces(a, o) { 0 } else { 1 };
            if nr > slack {
                continue;
            }
            self.sel[depth].push(a);
            let f = self.subsets(depth, used, o, a + 1, np, nr, slack, rmax);
            self.sel[depth].pop();
            if f {
                return true;
            }
        }
        false
    }

    fn dfs(&mut self, depth: usize, used: usize) -> bool {
        self.nodes += 1;
        if self.nodes & 0x3FF == 0 && Instant::now() > self.deadline {
            self.timed_out = true;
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
        if self.sel.len() <= depth {
            self.sel.push(Vec::new());
        }
        self.sel[depth].clear();
        if self.allow_not {
            // NOT: needs slack >= 1 (operand reducing) or >= 2
            for a in 0..self.nn {
                if self.op[a] == 2 {
                    continue;
                }
                let red = self.reduces(a, 2);
                if slack < if red { 1 } else { 2 } {
                    continue;
                }
                let t = !self.tab[a] & self.mask;
                self.sel[depth].clear();
                self.sel[depth].push(a);
                if self.place(depth, used, 2, t, 1) {
                    return true;
                }
            }
            self.sel[depth].clear();
        }
        for o in 0..2u8 {
            let init = if o == 0 { self.mask } else { 0 };
            if self.subsets(depth, used, o, 0, init, 0, slack, r) {
                return true;
            }
        }
        false
    }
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

// expand to fan-in-2 gates: (op, a, b) over node indices
fn to_binary(n: usize, gates: &[Gate]) -> Vec<(u8, usize, usize)> {
    let ninp = 2 * n;
    let mut out = Vec::new();
    let mut map: Vec<usize> = (0..ninp).collect(); // normal-form node -> binary node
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

// independent re-check on every cell with explicit input bits
fn verify(n: usize, target: u64, bin: &[(u8, usize, usize)], allow_not: bool) -> bool {
    let ninp = 2 * n;
    for u in 0..n {
        for v in 0..n {
            let mut val = vec![false; ninp + bin.len()];
            val[u] = true;
            val[n + v] = true;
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
            if *val.last().unwrap() != (target >> (u * n + v) & 1 == 1) {
                return false;
            }
        }
    }
    true
}

fn fmt_circ(n: usize, bin: &[(u8, usize, usize)]) -> String {
    let ninp = 2 * n;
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

thread_local! {
    static ENUM_CAP: std::cell::Cell<usize> = std::cell::Cell::new(0);
    static ENUM_OUT: std::cell::RefCell<(Vec<Vec<Gate>>, bool)> = std::cell::RefCell::new((Vec::new(), false));
}

fn solve(n: usize, target: u64, allow_not: bool, k_start: usize, limit: f64, verbose: bool) -> Res {
    let ninp = 2 * n;
    let mask = if n * n == 64 { !0 } else { (1u64 << (n * n)) - 1 };
    let rows: Vec<u64> = (0..n).map(|u| (target >> (u * n)) & ((1u64 << n) - 1)).collect();
    let cols: Vec<u64> = (0..n)
        .map(|v| {
            let mut c = 0u64;
            for u in 0..n {
                c |= (target >> (u * n + v) & 1) << u;
            }
            c
        })
        .collect();
    // Unread x's must all have identical rows; with monotone gates an unread row is
    // also contained in every other row (C(e_u,e_v) = C(0,e_v) <= C(e_w,e_v)).
    let (allow_x, gx, allow_y, gy);
    if allow_not {
        allow_x = (1u32 << n) - 1;
        allow_y = (1u32 << n) - 1;
        gx = (0..n).map(|u| rows.iter().filter(|&&r| r == rows[u]).count()).max().unwrap() as u32;
        gy = (0..n).map(|v| cols.iter().filter(|&&r| r == cols[v]).count()).max().unwrap() as u32;
    } else {
        let mut ax = 0u32;
        for u in 0..n {
            if rows.iter().all(|&r| rows[u] & !r == 0) {
                ax |= 1 << u;
            }
        }
        let mut ay = 0u32;
        for v in 0..n {
            if cols.iter().all(|&c| cols[v] & !c == 0) {
                ay |= 1 << v;
            }
        }
        allow_x = ax;
        allow_y = ay;
        gx = ax.count_ones();
        gy = ay.count_ones();
    }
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
        ux: (1u32 << n) - 1,
        uy: (1u32 << n) - 1,
        allow_x,
        gx,
        allow_y,
        gy,
        nodes: 0,
        deadline: start + Duration::from_secs_f64(limit),
        timed_out: false,
        sel: Vec::new(),
        pairs: Vec::new(),
        dfull: [0; W],
        up: vec![[0; W]; MAXN],
        fun: vec![[0; W]; MAXN],
        dn: vec![[0; W]; MAXN],
        ucnt: 0,
        use_unate: std::env::var("NOUNATE").is_err(),
        info_max: std::env::var("INFOMAX").map(|x| x.parse().unwrap()).unwrap_or(3),
        enumerate: false,
        cap: 0,
        sols: Vec::new(),
        stack: Vec::new(),
        capped: false,
    };
    let ecap = ENUM_CAP.with(|c| c.get());
    if ecap > 0 {
        s.enumerate = true;
        s.cap = ecap;
    }
    for p in 0..n * n {
        for q in 0..n * n {
            if target >> p & 1 == 1 && target >> q & 1 == 0 {
                s.pairs.push((p as u8, q as u8));
            }
        }
    }
    assert!(s.pairs.len() <= 64 * W);
    for i in 0..s.pairs.len() {
        s.dfull[i / 64] |= 1 << (i % 64);
    }
    for u in 0..n {
        s.tab[u] = row_mask(n, u);
        s.tab[n + u] = col_mask(n, u);
    }
    for j in 0..ninp {
        s.set_cover(j);
    }
    let comps0 = s.needed(s.ux, s.uy) as usize;
    let mut k = k_start.max(comps0.saturating_sub(1)).max(1);
    let kmax: usize = std::env::var("KMAX").map(|x| x.parse().unwrap()).unwrap_or(1000);
    loop {
        assert!(k < 60);
        if k > kmax {
            // all sizes <= kmax refuted
            return Res { exact: false, lb: k, found: None, nodes: s.nodes, secs: start.elapsed().as_secs_f64() };
        }
        s.k = k;
        s.nn = ninp;
        s.ux = (1u32 << n) - 1;
        s.uy = (1u32 << n) - 1;
        s.gates.clear();
        let t0 = Instant::now();
        let nodes0 = s.nodes;
        let ok = s.dfs(0, 0) || (s.enumerate && !s.sols.is_empty());
        if s.enumerate && ok {
            let sols = std::mem::take(&mut s.sols);
            let partial = s.timed_out;
            let first = sols[0].clone();
            ENUM_OUT.with(|o| *o.borrow_mut() = (sols, partial || s.capped));
            let bin = to_binary(n, &first);
            assert_eq!(bin.len(), k);
            return Res { exact: true, lb: k, found: Some(bin), nodes: s.nodes, secs: start.elapsed().as_secs_f64() };
        }
        if s.enumerate && s.timed_out {
            ENUM_OUT.with(|o| *o.borrow_mut() = (Vec::new(), true));
            return Res { exact: false, lb: k, found: None, nodes: s.nodes, secs: start.elapsed().as_secs_f64() };
        }
        if verbose {
            unsafe {
                let (a, b, c) = (UCALLS, USTEPS, UGIVE);
                eprintln!("    ucover calls {} steps {} giveups {}", a, b, c);
            }
            eprintln!(
                "  {} k={} -> {} ({:.2}s, {} nodes)",
                if allow_not { "c" } else { "m" },
                k,
                if ok { "SAT" } else if s.timed_out { "TIMEOUT" } else { "UNSAT" },
                t0.elapsed().as_secs_f64(),
                s.nodes - nodes0
            );
        }
        if ok {
            s.gates.reverse();
            let bin = to_binary(n, &s.gates);
            assert_eq!(bin.len(), k);
            assert!(verify(n, target, &bin, allow_not), "verification failed");
            return Res { exact: true, lb: k, found: Some(bin), nodes: s.nodes, secs: start.elapsed().as_secs_f64() };
        }
        if s.timed_out {
            let secs = start.elapsed().as_secs_f64();
            // upper bound: look for any circuit of size k+1, k+2, ... (short time each)
            let ublim: f64 = std::env::var("UBLIM").map(|x| x.parse().unwrap()).unwrap_or(30.0);
            let mut found = None;
            for kk in k + 1..if ublim > 0.0 { k + 7 } else { k + 1 } {
                s.k = kk;
                s.nn = ninp;
                s.ux = (1u32 << n) - 1;
                s.uy = (1u32 << n) - 1;
                s.gates.clear();
                s.timed_out = false;
                s.deadline = Instant::now() + Duration::from_secs_f64(ublim);
                let ok = s.dfs(0, 0);
                if verbose {
                    eprintln!("  ub search k={} -> {}", kk, if ok { "SAT" } else if s.timed_out { "TIMEOUT" } else { "UNSAT" });
                }
                if ok {
                    s.gates.reverse();
                    let bin = to_binary(n, &s.gates);
                    assert_eq!(bin.len(), kk);
                    assert!(verify(n, target, &bin, allow_not), "verification failed");
                    found = Some(bin);
                    break;
                }
                if !s.timed_out {
                    // exhausted: no minimal-form circuit of size kk; continue
                }
            }
            return Res { exact: false, lb: k, found, nodes: s.nodes, secs };
        }
        k += 1;
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // ex perm <t comma> <limit_c> <limit_m> [m_start]
    // ex grid <n> <hex> <limit_c> <limit_m> [m_start]
    // ex all3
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
            // m >= c since a monotone circuit is a circuit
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
                rc.found.as_ref().map(|g| fmt_circ(n, g)).unwrap_or("-".into()),
                rm.found.as_ref().map(|g| fmt_circ(n, g)).unwrap_or("-".into()),
            );
        }
        "c" | "m" => {
            // ex c|m <perm> <limit> <kstart>: one value only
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
                r.found.as_ref().map(|g| fmt_circ(n, g)).unwrap_or("-".into())
            );
        }
        "enum" => {
            // ex enum <n> <hex> <c|m> <limit_s> <cap> [kstart]
            let n: usize = args[2].parse().unwrap();
            let target = u64::from_str_radix(&args[3], 16).unwrap();
            let allow_not = args[4] == "c";
            let lim: f64 = args[5].parse().unwrap();
            let cap: usize = args[6].parse().unwrap();
            let ks: usize = args.get(7).map(|x| x.parse().unwrap()).unwrap_or(0);
            let is_input = (0..n).any(|u| row_mask(n, u) == target || col_mask(n, u) == target);
            if is_input {
                println!("ENUM\t{}\t{:x}\t{}\t0\tcomplete\t1\t0.00\t0", n, target, args[4]);
                println!("C\t");
                return;
            }
            ENUM_CAP.with(|c| c.set(cap));
            let r = solve(n, target, allow_not, ks, lim, verbose);
            let (sols, partial) = ENUM_OUT.with(|o| o.borrow().clone());
            let capped = sols.len() >= cap;
            let status = if !r.exact { "timeout_nok" } else if capped { "capped" } else if partial { "timeout" } else { "complete" };
            println!("ENUM\t{}\t{:x}\t{}\t{}\t{}\t{}\t{:.2}\t{}", n, target, args[4], if r.exact { r.lb.to_string() } else { format!(">={}", r.lb) }, status, sols.len(), r.secs, r.nodes);
            let ninp = 2 * n;
            for mut g in sols {
                g.reverse(); // stack is in placement order already; keep as is
                g.reverse();
                let bin = to_binary(n, &g);
                assert_eq!(bin.len(), r.lb);
                assert!(verify(n, target, &bin, allow_not), "verification failed");
                let _ = ninp;
                let txt: Vec<String> = g
                    .iter()
                    .map(|x| format!("{}{}", ["A", "O", "N"][x.op as usize], x.args.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(",")))
                    .collect();
                println!("C\t{}", txt.join(" "));
            }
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
