// cdprs: exact circuit size c (fan-in-2 AND/OR plus NOT, NOT counted) on promise grids by a polarity-aware
// "trees + defects" DP.  Mode c analogue of mdprs (see ../mdp.py and ../notes.md for the monotone version).
//
// Decomposition of a minimal circuit (all gates used): cut at the shared nodes (fan-out >= 2; inputs and gates,
// NOT gates included).  Pieces are trees of fan-out-1 AND/OR/NOT gates; leaf slots are input occurrences and
// copies of shared gates.  #gates = #slots - #trees + #NOT, i.e. k + 1 = I + E + n.
//
// Polarity.  In a tree, pi(g) = parity of the NOT gates between g and the tree root.  A shared gate w gets a
// class sigma(w): 0 = every path from w to the output has an even number of NOTs, 1 = every path odd, 2 = mixed
// or unknown.  The main tree's root has class 0.  The class is checked at the copies: a copy of w at parity pi
// in a tree of class s needs pi ^ s = sigma(w) (class-2 trees only accept class-2 copies).
//
// Filter for a subformula g over slot set S (necessary conditions):
//  * main tree: cut {g} + (main slots outside S) is exact, f = F(g, X); in a shared tree X = the input variables
//    with a slot outside S (f is a function of g and those inputs).
//  * a pair f(p)=1, f(q)=0 not separated (either way) by any member of X must be separated by g; upward if the
//    orientation e = class(tree) ^ pi(g) is 0 (f monotone in g), downward if e = 1, either way if class 2.
//  * main tree, all of its NOT gates inside S (d = n_main, then pi = 0): F is monotone in all arguments, so the
//    pairs not UP-separated by X must be up-separated by g.
// fast non-cryptographic hasher (Fx multiply-rotate with a final mix); SipHash was ~30% of the run time
#[derive(Default, Clone, Copy)]
struct Fx(u64);
impl Fx {
    #[inline]
    fn add(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x517cc1b727220a95);
    }
}
impl std::hash::Hasher for Fx {
    #[inline]
    fn finish(&self) -> u64 {
        let mut h = self.0;
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51afd7ed558ccd);
        h ^ (h >> 33)
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.add(b as u64);
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64)
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64)
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i)
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64)
    }
}
type HashMap<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<Fx>>;
use std::rc::Rc;
use std::time::Instant;

const W: usize = 8;
type PM = [u64; W];
// number of pair-mask words in use for the current grid (all words above it are zero everywhere)
static NW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(W);
#[inline]
fn nw() -> usize {
    NW.load(std::sync::atomic::Ordering::Relaxed)
}
type Key = (u32, u8, u8); // slot set, #NOT inside, parity

#[derive(Clone, Copy)]
enum Bp {
    Leaf(usize),
    Op(bool, Key, u64, Key, u64),
    Not(Key, u64),
}

type Tree = HashMap<Key, Vec<(u64, Bp)>>;

#[derive(Clone)]
struct Slot {
    kind: u8, // 0 input, 1 shared copy
    id: usize,
    t: u64,
    sig: u8,
}

struct Ctx {
    r: usize,
    q: usize,
    f: u64,
    full: u64,
    nin: usize,
    intab: Vec<u64>,
    pairs: Vec<(u64, u64)>,
    all: PM,
    infun: Vec<PM>,
    inup: Vec<PM>,
    imin: usize,
    upc: HashMap<u64, PM>,
    func: HashMap<u64, PM>,
    nruns: u64,
    nent: u64,
    ncand: [u64; 3],
    nmain: u64,
    nunate: u64,
    nounate: bool,
    nohole: bool,
    force_pi: Option<u8>,
    nhole_g: u64,
    nhole_ctx: u64,
    noreuse: bool,
    tmain: f64,
    tmain1: f64,
    nmain1: u64,
    tshared: f64,
    sigs: Vec<u8>, // which classes to try for shared gates (default 0,1,2)
    group: Vec<(Vec<usize>, Vec<usize>)>, // grid automorphisms fixing f (identity excluded): input perm, cell perm
}

fn perms(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut out = vec![];
    for p in perms(n - 1) {
        for i in 0..n {
            let mut v = p.clone();
            v.insert(i, n - 1);
            out.push(v);
        }
    }
    out
}

fn apply_cells(t: u64, cp: &[usize]) -> u64 {
    let mut o = 0u64;
    let mut y = t;
    while y != 0 {
        let c = y.trailing_zeros() as usize;
        y &= y - 1;
        o |= 1u64 << cp[c];
    }
    o
}

fn popc(x: u32) -> usize {
    x.count_ones() as usize
}

fn and_pm(a: &mut PM, b: &PM) {
    for w in 0..nw() {
        a[w] &= !b[w];
    }
}

fn is_zero(a: &PM) -> bool {
    a[..nw()].iter().all(|&x| x == 0)
}

fn subset(a: &PM, b: &PM) -> bool {
    // a subset of b
    (0..nw()).all(|w| a[w] & !b[w] == 0)
}

struct Filt {
    ulist: Vec<(u64, u64)>, // uncovered pairs grouped by their one-cell p: (bit p, zero cells q)
    ufun: PM,
    fi: (u64, u64),
    uup: PM,
    ui: (u64, u64),
}

impl Ctx {
    fn new(r: usize, q: usize, f: u64) -> Ctx {
        let p = r * q;
        let full = if p == 64 { !0u64 } else { (1u64 << p) - 1 };
        let mut intab = vec![];
        for u in 0..r {
            intab.push((0..q).fold(0u64, |a, v| a | 1u64 << (u * q + v)));
        }
        for v in 0..q {
            intab.push((0..r).fold(0u64, |a, u| a | 1u64 << (u * q + v)));
        }
        let mut pairs = vec![];
        for a in 0..p {
            if f >> a & 1 == 1 {
                for b in 0..p {
                    if f >> b & 1 == 0 {
                        pairs.push((1u64 << a, 1u64 << b));
                    }
                }
            }
        }
        assert!(pairs.len() <= 64 * W);
        NW.store(pairs.len().div_ceil(64).max(1), std::sync::atomic::Ordering::Relaxed);
        let mut all = [0u64; W];
        for i in 0..pairs.len() {
            all[i / 64] |= 1u64 << (i % 64);
        }
        let rows: Vec<u64> = (0..r).map(|u| (f >> (u * q)) & ((1u64 << q) - 1)).collect();
        let cols: Vec<u64> = (0..q).map(|v| (0..r).fold(0u64, |a, u| a | ((f >> (u * q + v)) & 1) << u)).collect();
        // mode c: a set of >= 2 unread x inputs needs identical rows; one unread input is always possible
        let maxun = |vecs: &Vec<u64>| -> usize { vecs.iter().map(|&x| vecs.iter().filter(|&&y| y == x).count()).max().unwrap_or(1) };
        let nin = r + q;
        let imin = nin - maxun(&rows) - maxun(&cols);
        let sigs: Vec<u8> = std::env::var("SIGS").ok().map(|s| s.bytes().map(|b| b - b'0').collect()).unwrap_or(vec![2]);
        let mut c = Ctx { r, q, f, full, nin, intab: intab.clone(), pairs, all, infun: vec![], inup: vec![], imin, group: vec![], upc: HashMap::default(), func: HashMap::default(), nruns: 0, nent: 0, ncand: [0; 3], nmain: 0, nunate: 0, nounate: std::env::var("NOUNATE").is_ok(), nohole: std::env::var("NOHOLE").is_ok(), force_pi: None, nhole_g: 0, nhole_ctx: 0, noreuse: std::env::var("NOREUSE").is_ok(), tmain: 0.0, tmain1: 0.0, nmain1: 0, tshared: 0.0, sigs };
        c.infun = intab.iter().map(|&t| c.funm(t)).collect();
        c.inup = intab.iter().map(|&t| c.upm(t)).collect();
        if std::env::var("NOSYM").is_err() {
            // automorphisms: for each row permutation, the column permutations follow by matching columns
            let bit = |u: usize, v: usize| -> u64 { f >> (u * q + v) & 1 };
            for tr in 0..(if r == q { 2 } else { 1 }) {
                for pr in perms(r) {
                    // cand[v] = columns w such that f(u,v) = image(u,w) for all u
                    let img = |u: usize, w: usize| -> u64 { if tr == 0 { bit(pr[u], w) } else { bit(w, pr[u]) } };
                    let cand: Vec<Vec<usize>> = (0..q).map(|v| (0..q).filter(|&w| (0..r).all(|u| bit(u, v) == img(u, w))).collect()).collect();
                    if cand.iter().any(|c| c.is_empty()) {
                        continue;
                    }
                    // enumerate bijections
                    let mut pc = vec![0usize; q];
                    let mut usedw = vec![false; q];
                    fn rec(v: usize, q: usize, cand: &Vec<Vec<usize>>, pc: &mut Vec<usize>, usedw: &mut Vec<bool>, out: &mut Vec<Vec<usize>>) {
                        if v == q {
                            out.push(pc.clone());
                            return;
                        }
                        for &w in &cand[v] {
                            if !usedw[w] {
                                usedw[w] = true;
                                pc[v] = w;
                                rec(v + 1, q, cand, pc, usedw, out);
                                usedw[w] = false;
                            }
                        }
                    }
                    let mut pcs = vec![];
                    rec(0, q, &cand, &mut pc, &mut usedw, &mut pcs);
                    for pc in pcs {
                        let mut cp = vec![0usize; p];
                        let mut ip = vec![0usize; nin];
                        for u in 0..r {
                            for v in 0..q {
                                cp[u * q + v] = if tr == 0 { pr[u] * q + pc[v] } else { pc[v] * q + pr[u] };
                            }
                        }
                        for u in 0..r {
                            ip[u] = if tr == 0 { pr[u] } else { r + pr[u] };
                        }
                        for v in 0..q {
                            ip[r + v] = if tr == 0 { r + pc[v] } else { pc[v] };
                        }
                        let ident = (0..p).all(|i| cp[i] == i);
                        if !ident {
                            assert_eq!(apply_cells(f, &cp), f);
                            for i in 0..nin {
                                assert_eq!(apply_cells(intab[i], &cp), intab[ip[i]]);
                            }
                            c.group.push((ip, cp));
                        }
                    }
                }
            }
        }
        c
    }

    fn masks(&self, t: u64) -> (PM, PM) {
        let mut up = [0u64; W];
        let mut fu = [0u64; W];
        for (i, &(pp, qq)) in self.pairs.iter().enumerate() {
            let a = t & pp != 0;
            let b = t & qq != 0;
            if a && !b {
                up[i / 64] |= 1u64 << (i % 64);
            }
            if a != b {
                fu[i / 64] |= 1u64 << (i % 64);
            }
        }
        (up, fu)
    }
    fn upm(&mut self, t: u64) -> PM {
        if let Some(m) = self.upc.get(&t) {
            return *m;
        }
        let (u, f) = self.masks(t);
        self.upc.insert(t, u);
        self.func.insert(t, f);
        u
    }
    fn funm(&mut self, t: u64) -> PM {
        if let Some(m) = self.func.get(&t) {
            return *m;
        }
        let (u, f) = self.masks(t);
        self.upc.insert(t, u);
        self.func.insert(t, f);
        f
    }

    fn interval_of(&self, unc: &PM) -> (u64, u64) {
        let (mut ni, mut no) = (0u64, 0u64);
        for w in 0..nw() {
            let mut y = unc[w];
            while y != 0 {
                let b = y.trailing_zeros() as usize;
                y &= y - 1;
                let (pp, qq) = self.pairs[w * 64 + b];
                ni |= pp;
                no |= qq;
            }
        }
        (ni, no)
    }

    #[allow(clippy::too_many_arguments)]
    fn tree_dp(&mut self, slots: &[Slot], univ: u32, var_all: &[u32], main: bool, sig_root: u8, nmax: usize,
               nmain: Option<usize>, nall: usize, maxsize: usize, base: Option<&Tree>) -> Tree {
        let full = self.full;
        let sup: Vec<PM> = slots.iter().map(|s| s.t).collect::<Vec<_>>().iter().map(|&t| self.upm(t)).collect();
        let sfu: Vec<PM> = slots.iter().map(|s| s.t).collect::<Vec<_>>().iter().map(|&t| self.funm(t)).collect();
        let mut fc: HashMap<u32, Rc<Filt>> = HashMap::default();
        let filt = |s: u32, ctx: &Ctx, fc: &mut HashMap<u32, Rc<Filt>>| -> Rc<Filt> {
            if let Some(x) = fc.get(&s) {
                return x.clone();
            }
            let mut ufun = ctx.all;
            let mut uup = ctx.all;
            if main {
                let mut y = univ & !s;
                while y != 0 {
                    let i = y.trailing_zeros() as usize;
                    y &= y - 1;
                    and_pm(&mut ufun, &sfu[i]);
                    and_pm(&mut uup, &sup[i]);
                }
            } else {
                for v in 0..ctx.nin {
                    if var_all[v] & !s != 0 {
                        and_pm(&mut ufun, &ctx.infun[v]);
                        and_pm(&mut uup, &ctx.inup[v]);
                    }
                }
            }
            let fi = ctx.interval_of(&ufun);
            let ui = ctx.interval_of(&uup);
            let mut ul: Vec<(u64, u64)> = vec![];
            for w in 0..(if !main && sig_root == 2 { nw() } else { 0 }) {
                let mut yy = ufun[w];
                while yy != 0 {
                    let b = yy.trailing_zeros() as usize;
                    yy &= yy - 1;
                    let (pp, qq) = ctx.pairs[w * 64 + b];
                    if let Some(e) = ul.iter_mut().find(|e| e.0 == pp) {
                        e.1 |= qq;
                    } else {
                        ul.push((pp, qq));
                    }
                }
            }
            let x = Rc::new(Filt { ulist: ul, ufun, fi, uup, ui });
            fc.insert(s, x.clone());
            x
        };
        // test a table t for key (S,d,pi)
        let ok = |t: u64, fl: &Filt, d: usize, pi: u8| -> bool {
            if t == 0 || t == full {
                return false;
            }
            // main tree with all its NOTs inside S, or any tree with ALL NOTs of the circuit inside S:
            // the rest of the circuit is monotone in g and in X
            if (main && nmain == Some(d)) || (!main && d == nall) {
                // class 2 means "unknown", so it stays allowed here (no NOT outside: parity 0 everywhere)
                if pi != 0 || (!main && sig_root == 1) {
                    return false;
                }
                let (ni, no) = fl.ui;
                return t & ni == ni && t & no == 0;
            }
            let e = if sig_root == 2 { 2 } else { sig_root ^ pi };
            let (ni, no) = fl.fi;
            match e {
                0 => t & ni == ni && t & no == 0,
                1 => t & no == no && t & ni == 0,
                _ => fl.ulist.iter().all(|&(pp, qq)| if t & pp != 0 { t & qq == 0 } else { t & qq == qq }),
            }
        };
        let mut tm: Tree = HashMap::default();
        let mut bysize: Vec<Vec<Key>> = vec![vec![]; 34];
        let idxs: Vec<usize> = (0..slots.len()).filter(|&i| univ >> i & 1 == 1).collect();
        let m = idxs.len().min(maxsize);
        // reuse (step 2): entries over input-only subsets come from the skeleton's first shared-tree DP; they
        // do not depend on the shared tables (the shared-tree filter depends only on S and the global slots)
        let newmask: u32 = match base {
            Some(_) => idxs.iter().filter(|&&i| slots[i].kind == 1).fold(0u32, |a, &i| a | 1 << i),
            None => univ,
        };
        let old = univ & !newmask;
        let mut oldsize: Vec<Vec<Key>> = vec![vec![]; 34];
        if let Some(b) = base {
            for (&key, list) in b.iter() {
                if key.0 & !old == 0 && key.1 as usize <= nmax && popc(key.0) <= m {
                    tm.insert(key, list.clone());
                    oldsize[popc(key.0)].push(key);
                }
            }
        }
        // NOT closure helper on a set of keys of one size
        let not_closure = |keys: Vec<Key>, tm: &mut Tree, fl_of: &mut dyn FnMut(u32) -> Rc<Filt>, ctx: &mut Ctx, out: &mut Vec<Key>| {
            let mut newm: HashMap<Key, HashMap<u64, Bp>> = HashMap::default();
            for key in keys {
                let (s, d, pi) = key;
                if d as usize + 1 > nmax {
                    continue;
                }
                let fl = fl_of(s);
                let nk = (s, d + 1, pi ^ 1);
                let src: Vec<u64> = tm[&key].iter().filter(|e| !matches!(e.1, Bp::Not(..))).map(|e| e.0).collect();
                for g in src {
                    let t = full & !g;
                    if ok(t, &fl, d as usize + 1, pi ^ 1) {
                        newm.entry(nk).or_default().entry(t).or_insert(Bp::Not(key, g));
                    }
                }
            }
            for (k2, d) in newm {
                let e = tm.entry(k2).or_default();
                let fresh = e.is_empty();
                for (t, b) in d {
                    if !e.iter().any(|x| x.0 == t) {
                        e.push((t, b));
                    }
                }
                if fresh && !e.is_empty() {
                    out.push(k2);
                }
            }
        };
        // leaves
        {
            let mut keys1 = vec![];
            for &i in &idxs {
                if newmask >> i & 1 == 0 {
                    continue;
                }
                let s = 1u32 << i;
                let sl = &slots[i];
                let fl = filt(s, self, &mut fc);
                let pis: Vec<u8> = if sl.kind == 0 || sl.sig == 2 {
                    if sl.kind == 1 && sl.sig == 2 && sig_root != 2 && !main {
                        vec![0, 1]
                    } else {
                        vec![0, 1]
                    }
                } else if !main && sig_root == 2 {
                    vec![]
                } else {
                    let sr = if main { 0 } else { sig_root };
                    vec![sl.sig ^ sr]
                };
                for pi in pis {
                    if self.force_pi.is_some_and(|fp| fp != pi) {
                        continue;
                    }
                    if ok(sl.t, &fl, 0, pi) {
                        let k = (s, 0u8, pi);
                        tm.insert(k, vec![(sl.t, Bp::Leaf(i))]);
                        keys1.push(k);
                    }
                }
            }
            let mut extra = vec![];
            let mut fl_of = |s: u32| -> Rc<Filt> { fc.get(&s).unwrap().clone() };
            // NOT chains on leaves: closure over increasing d (only one NOT on top of a non-NOT entry)
            not_closure(keys1.clone(), &mut tm, &mut fl_of, self, &mut extra);
            bysize[1] = keys1;
            bysize[1].extend(extra);
        }
        // all keys per size (new and reused) indexed by S, for an indexed join of disjoint pairs
        let mut allk: Vec<Vec<Key>> = vec![vec![]; 34];
        let mut idx: Vec<HashMap<u32, Vec<Key>>> = vec![HashMap::default(); 34];
        for sz in 0..34 {
            for &k in bysize[sz].iter().chain(oldsize[sz].iter()) {
                allk[sz].push(k);
                idx[sz].entry(k.0).or_default().push(k);
            }
        }
        let binom = |n: usize, r: usize| -> u64 {
            if r > n { return 0; }
            let mut x = 1u64;
            for i in 0..r { x = x * (n - i) as u64 / (i + 1) as u64; }
            x
        };
        let mut plist: Vec<(Key, Key)> = vec![];
        let mut pos = [0u32; 32];
        for size in 2..=m {
            let mut newm: HashMap<Key, Vec<(u64, Bp)>> = HashMap::default();
            for a in 1..=size / 2 {
                let b = size - a;
                plist.clear();
                for &ka in &allk[a] {
                    let sa = ka.0;
                    let compl = univ & !sa;
                    let need_new = sa & newmask == 0;
                    let mut take = |kb: Key, plist: &mut Vec<(Key, Key)>| {
                        let sb = kb.0;
                        if a == b && sa > sb { return; }
                        if need_new && sb & newmask == 0 { return; }
                        if kb.2 != ka.2 || (ka.1 + kb.1) as usize > nmax { return; }
                        plist.push((ka, kb));
                    };
                    if (allk[b].len() as u64) <= binom(popc(compl), b) {
                        for &kb in &allk[b] {
                            if kb.0 & sa == 0 { take(kb, &mut plist); }
                        }
                    } else {
                        // enumerate the b-subsets of compl
                        let mut l = 0usize;
                        let mut yc = compl;
                        while yc != 0 {
                            pos[l] = yc.trailing_zeros();
                            yc &= yc - 1;
                            l += 1;
                        }
                        let mut c: u64 = (1u64 << b) - 1;
                        while c < (1u64 << l) {
                            let mut sb = 0u32;
                            let mut y = c;
                            while y != 0 {
                                let i = y.trailing_zeros() as usize;
                                y &= y - 1;
                                sb |= 1 << pos[i];
                            }
                            if let Some(v) = idx[b].get(&sb) {
                                for &kb in v { take(kb, &mut plist); }
                            }
                            let t = c | (c - 1);
                            c = (t + 1) | (((!t & (t + 1)) - 1) >> (c.trailing_zeros() + 1));
                        }
                    }
                }
                {
                    for &(ka, kb) in plist.iter() {
                        let (sa, da, pa) = ka;
                        let (sb, db, _pb) = kb;
                        let s = sa | sb;
                        let d = da + db;
                        let fl = filt(s, self, &mut fc);
                        let key = (s, d, pa);
                        let ta = &tm[&ka];
                        let tb = &tm[&kb];
                        // the test of ok() specialised once per key: 0 up-interval, 1 down-interval, 2 either-way, 3 none
                        let dd = d as usize;
                        let (mode, ni, no) = if (main && nmain == Some(dd)) || (!main && dd == nall) {
                            if pa != 0 || (!main && sig_root == 1) { (3u8, 0, 0) } else { (0u8, fl.ui.0, fl.ui.1) }
                        } else {
                            let e = if sig_root == 2 { 2 } else { sig_root ^ pa };
                            (e, fl.fi.0, fl.fi.1)
                        };
                        if mode == 3 {
                            continue;
                        }
                        let ent = newm.entry(key).or_default();
                        for &(g, _) in ta {
                            for &(h, _) in tb {
                                for (or, x) in [(false, g & h), (true, g | h)] {
                                    if x == 0 || x == full {
                                        continue;
                                    }
                                    let good = match mode {
                                        0 => x & ni == ni && x & no == 0,
                                        1 => x & no == no && x & ni == 0,
                                        _ => fl.ulist.iter().all(|&(pp, qq)| if x & pp != 0 { x & qq == 0 } else { x & qq == qq }),
                                    };
                                    if good {
                                        ent.push((x, Bp::Op(or, ka, g, kb, h)));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            let mut keys = vec![];
            // process in increasing d so that NOT closure sees complete sets
            let mut nk: Vec<(Key, Vec<(u64, Bp)>)> = newm.into_iter().collect();
            nk.sort_by_key(|x| x.0 .1);
            for (k2, mut d) in nk {
                if !d.is_empty() {
                    d.sort_unstable_by_key(|e| e.0);
                    d.dedup_by_key(|e| e.0);
                    keys.push(k2);
                    tm.insert(k2, d);
                }
            }
            let mut extra = vec![];
            let mut fl_of = |s: u32| -> Rc<Filt> { fc.get(&s).unwrap().clone() };
            // apply NOT to join entries; NOT results with d+1 may merge with join entries of the same key
            not_closure(keys.clone(), &mut tm, &mut fl_of, self, &mut extra);
            bysize[size] = keys;
            bysize[size].extend(extra);
            for &k in &bysize[size] {
                allk[size].push(k);
                idx[size].entry(k.0).or_default().push(k);
            }
        }
        self.nruns += 1;
        self.nent += tm.values().map(|v| v.len() as u64).sum::<u64>();
        tm
    }

    fn compositions(n: usize) -> Vec<Vec<usize>> {
        if n == 0 {
            return vec![vec![]];
        }
        let mut out = vec![];
        for x in 1..=n {
            for mut rest in Ctx::compositions(n - x) {
                let mut v = vec![x];
                v.append(&mut rest);
                out.push(v);
            }
        }
        out
    }

    fn jobs(&self, k: usize) -> Vec<(Vec<usize>, Vec<usize>, usize)> {
        let mut out = vec![];
        if k + 1 < self.imin {
            return out;
        }
        let dmax = k + 1 - self.imin;
        // (dup multiset, shared extra reads, NOT budget); cheapest skeletons first
        for d in 0..=dmax {
            for u in 0..=d {
                for e in 0..=d - u {
                    let nb = d - u - e;
                    let mut dup = vec![0usize; u];
                    loop {
                        // symmetry: the dup multiset must be lex-minimal in its orbit
                        let canon = self.group.iter().all(|(ip, _)| {
                            let mut im: Vec<usize> = dup.iter().map(|&v| ip[v]).collect();
                            im.sort();
                            dup <= im
                        });
                        if canon {
                            for phis in Ctx::compositions(e) {
                                out.push((dup.clone(), phis, nb));
                            }
                        }
                        let mut i = u;
                        let mut done = true;
                        while i > 0 {
                            i -= 1;
                            if dup[i] + 1 < self.nin {
                                dup[i] += 1;
                                for j in i + 1..u {
                                    dup[j] = dup[i];
                                }
                                done = false;
                                break;
                            }
                        }
                        if done {
                            break;
                        }
                    }
                }
            }
        }
        out
    }

    fn level(&mut self, k: usize) -> Option<Vec<(u8, usize, usize)>> {
        let jobs = self.jobs(k);
        let threads: usize = std::env::var("THREADS").ok().and_then(|x| x.parse().ok()).unwrap_or(1);
        if threads <= 1 {
            let mut cache = HashMap::default();
            let prof = std::env::var("PROF").is_ok();
            let mut agg: std::collections::BTreeMap<(usize, Vec<usize>, usize), (f64, u64, u64)> = Default::default();
            let mut found = None;
            for (dup, phis, nb) in &jobs {
                let t0 = Instant::now();
                let (m0, c0) = (self.nmain, self.ncand.iter().sum::<u64>());
                let g = self.skeleton(k, dup, phis, *nb, &mut cache);
                if prof {
                    let e = agg.entry((dup.len(), phis.clone(), *nb)).or_insert((0.0, 0, 0));
                    e.0 += t0.elapsed().as_secs_f64();
                    e.1 += self.nmain - m0;
                    e.2 += self.ncand.iter().sum::<u64>() - c0;
                }
                if g.is_some() {
                    found = g;
                    break;
                }
            }
            if prof {
                for (key, v) in &agg {
                    eprintln!("  skel u={} phis={:?} nb={}: {:.3}s mainruns={} cands={}", key.0, key.1, key.2, v.0, v.1, v.2);
                }
            }
            return found;
        }
        use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
        use std::sync::{Arc, Mutex};
        let jobs = Arc::new(jobs);
        let next = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let cnt = Arc::new([AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)]);
        let res: Arc<Mutex<Option<Vec<(u8, usize, usize)>>>> = Arc::new(Mutex::new(None));
        let (r, q, f) = (self.r, self.q, self.f);
        let mut hs = vec![];
        for _ in 0..threads {
            let (jobs, next, stop, res, cnt) = (jobs.clone(), next.clone(), stop.clone(), res.clone(), cnt.clone());
            hs.push(std::thread::spawn(move || {
                let mut c = Ctx::new(r, q, f);
                let mut cache = HashMap::default();
                loop {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= jobs.len() {
                        break;
                    }
                    let (dup, phis, nb) = &jobs[i];
                    if let Some(g) = c.skeleton(k, dup, phis, *nb, &mut cache) {
                        let mut lock = res.lock().unwrap();
                        if lock.is_none() {
                            *lock = Some(g);
                        }
                        stop.store(true, Ordering::Relaxed);
                        break;
                    }
                }
                cnt[0].fetch_add(c.nruns, Ordering::Relaxed);
                cnt[1].fetch_add(c.nent, Ordering::Relaxed);
                cnt[2].fetch_add(c.ncand[0], Ordering::Relaxed);
                cnt[3].fetch_add(c.ncand[1], Ordering::Relaxed);
                cnt[4].fetch_add(c.ncand[2], Ordering::Relaxed);
                cnt[5].fetch_add(c.nmain, Ordering::Relaxed);
            }));
        }
        for h in hs {
            h.join().unwrap();
        }
        self.nruns += cnt[0].load(Ordering::Relaxed);
        self.nent += cnt[1].load(Ordering::Relaxed);
        for i in 0..3 {
            self.ncand[i] += cnt[2 + i].load(Ordering::Relaxed);
        }
        self.nmain += cnt[5].load(Ordering::Relaxed);
        let out = res.lock().unwrap().clone();
        out
    }

    fn skeleton(&mut self, k: usize, dup: &[usize], phis: &[usize], nb: usize,
                cache: &mut HashMap<(Vec<usize>, u8, usize), Rc<Tree>>) -> Option<Vec<(u8, usize, usize)>> {
        let mut slots: Vec<Slot> = (0..self.nin).map(|v| Slot { kind: 0, id: v, t: self.intab[v], sig: 0 }).collect();
        for &v in dup {
            slots.push(Slot { kind: 0, id: v, t: self.intab[v], sig: 0 });
        }
        let mut var_all = vec![0u32; self.nin];
        for (i, s) in slots.iter().enumerate() {
            var_all[s.id] |= 1 << i;
        }
        let univ = ((1u64 << slots.len()) - 1) as u32;
        let mut chosen: Vec<(Key, u64, Rc<Tree>)> = vec![];
        self.place(k, &slots, &var_all, phis, nb, 0, univ, &mut chosen, 0, 0, dup, cache)
    }

    fn unate_ok(&mut self, slots: &[Slot], univ: u32, nm: usize) -> bool {
        let mut ups: Vec<PM> = vec![];
        let mut downs: Vec<PM> = vec![];
        let mut y = univ;
        while y != 0 {
            let i = y.trailing_zeros() as usize;
            y &= y - 1;
            let u = self.upm(slots[i].t);
            let f = self.funm(slots[i].t);
            let mut d = f;
            and_pm(&mut d, &u);
            ups.push(u);
            downs.push(d);
        }
        if nm == 0 {
            let mut unc = self.all;
            for u in &ups {
                and_pm(&mut unc, u);
            }
            return is_zero(&unc);
        }
        let n = ups.len();
        let mut asg = vec![0u8; n]; // 0 free, 1 plus, 2 minus
        fn rec(unc: PM, ups: &[PM], downs: &[PM], asg: &mut Vec<u8>, steps: &mut u64) -> bool {
            *steps += 1;
            if *steps > 200000 {
                return true; // give up: no prune
            }
            if is_zero(&unc) {
                return true;
            }
            // pick the uncovered pair with the fewest options (count first, build the option list once)
            let mut best: Option<(usize, usize, usize)> = None; // (count, w, b)
            'outer: for w in 0..nw() {
                let mut yy = unc[w];
                while yy != 0 {
                    let b = yy.trailing_zeros() as usize;
                    yy &= yy - 1;
                    let mut cnt = 0usize;
                    for i in 0..ups.len() {
                        if asg[i] != 2 && ups[i][w] >> b & 1 == 1 {
                            cnt += 1;
                        }
                        if asg[i] != 1 && downs[i][w] >> b & 1 == 1 {
                            cnt += 1;
                        }
                    }
                    if cnt == 0 {
                        return false;
                    }
                    if best.map_or(true, |x| cnt < x.0) {
                        best = Some((cnt, w, b));
                        if cnt == 1 {
                            break 'outer;
                        }
                    }
                }
            }
            let (_, w, b) = best.unwrap();
            let mut opts: Vec<(usize, u8)> = vec![];
            for i in 0..ups.len() {
                if asg[i] != 2 && ups[i][w] >> b & 1 == 1 {
                    opts.push((i, 1u8));
                }
                if asg[i] != 1 && downs[i][w] >> b & 1 == 1 {
                    opts.push((i, 2u8));
                }
            }
            let best = Some((0usize, opts));
            let (_, opts) = best.unwrap();
            for (i, o) in opts {
                let prev = asg[i];
                asg[i] = o;
                let mut u2 = unc;
                // apply all fixed orientations' coverage
                let m = if o == 1 { &ups[i] } else { &downs[i] };
                and_pm(&mut u2, m);
                if rec(u2, ups, downs, asg, steps) {
                    asg[i] = prev;
                    return true;
                }
                asg[i] = prev;
            }
            false
        }
        let mut steps = 0u64;
        rec(self.all, &ups, &downs, &mut asg, &mut steps)
    }

    fn separates_all(&mut self, slots: &[Slot], univ: u32) -> bool {
        let mut u = self.all;
        let mut y = univ;
        while y != 0 {
            let i = y.trailing_zeros() as usize;
            y &= y - 1;
            let m = self.funm(slots[i].t);
            and_pm(&mut u, &m);
        }
        is_zero(&u)
    }

    // main tree with exactly one NOT (see place); returns a checked-buildable circuit or None
    #[allow(clippy::too_many_arguments)]
    fn main_hole(&mut self, slots: &[Slot], univ: u32, var_all: &[u32], nb: usize, mm: i64, s: usize,
                 chosen: &mut Vec<(Key, u64, Rc<Tree>)>) -> Option<Vec<(u8, usize, usize)>> {
        if mm < 2 {
            return None;
        }
        let full = self.full;
        self.force_pi = Some(1);
        let tg = Rc::new(self.tree_dp(slots, univ, var_all, true, 0, 0, Some(1), nb, (mm - 1) as usize, None));
        self.force_pi = None;
        let mut gc: Vec<(u32, u64)> = vec![];
        for (&key, list) in tg.iter() {
            let (s1, d, pi) = key;
            if d != 0 || pi != 1 || popc(s1) as i64 > mm - 1 {
                continue;
            }
            // up-uncovered pairs w.r.t. the slots outside S1
            let mut uup = self.all;
            let mut y = univ & !s1;
            while y != 0 {
                let i = y.trailing_zeros() as usize;
                y &= y - 1;
                let m = self.upm(slots[i].t);
                and_pm(&mut uup, &m);
            }
            let (ni, no) = self.interval_of(&uup);
            for &(g, _) in list {
                if g & no == no && g & ni == 0 {
                    gc.push((s1, g));
                }
            }
        }
        gc.sort();
        self.nhole_g += gc.len() as u64;
        let hid = s; // the hole is built like an extra shared gate with id s
        for (s1, g) in gc {
            let h = full & !g;
            let mut nslots = slots.to_vec();
            let hi = nslots.len();
            if hi >= 32 {
                continue;
            }
            nslots.push(Slot { kind: 1, id: hid, t: h, sig: 0 });
            let nuniv = (univ & !s1) | (1u32 << hi);
            // NOT-free context: the up-masks of its slots must cover every pair
            let mut unc = self.all;
            let mut y = nuniv;
            while y != 0 {
                let i = y.trailing_zeros() as usize;
                y &= y - 1;
                let m = self.upm(nslots[i].t);
                and_pm(&mut unc, &m);
            }
            if !is_zero(&unc) {
                continue;
            }
            let cmax = mm - popc(s1) as i64; // context slots (hole included) <= cmax
            if cmax < 1 {
                continue;
            }
            self.nhole_ctx += 1;
            let t = Rc::new(self.tree_dp(&nslots, nuniv, var_all, true, 0, 0, Some(0), nb, cmax as usize, None));
            for (&key, list) in t.iter() {
                let (ss, d, pi) = key;
                if d == 0 && pi == 0 && popc(ss) as i64 <= cmax && list.iter().any(|&(x, _)| x == self.f) {
                    let mut t2: Tree = (*tg).clone();
                    let hk: Key = (s1, 1, 0);
                    t2.insert(hk, vec![(h, Bp::Not((s1, 0, 1), g))]);
                    chosen.push((hk, h, Rc::new(t2)));
                    chosen.push((key, self.f, t.clone()));
                    let out = self.build(&nslots, chosen);
                    chosen.pop();
                    chosen.pop();
                    return Some(out);
                }
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn place(&mut self, k: usize, slots: &[Slot], var_all: &[u32], phis: &[usize], nb: usize, j: usize, univ: u32,
             chosen: &mut Vec<(Key, u64, Rc<Tree>)>, used: usize, used_n: usize, dup: &[usize],
             cache: &mut HashMap<(Vec<usize>, u8, usize), Rc<Tree>>) -> Option<Vec<(u8, usize, usize)>> {
        let s = phis.len();
        if !self.separates_all(slots, univ) {
            return None;
        }
        if j == s {
            // main tree, one run per exact NOT count of the main tree
            // every total NOT count is handled by exactly one job (jobs enumerate the budget nb exactly)
            for nm in (nb - used_n)..=(nb - used_n) {
                let maxsize = (k + 1 + s) as i64 - (used + used_n + nm) as i64;
                if maxsize < 1 {
                    break;
                }
                // unate cover (necessary): push the main tree's NOTs to its leaves (De Morgan); f is then a
                // monotone read-once function of the leaves taken with signs, so some sign assignment of the
                // main slots must separate every pair (all signs + when the main tree has no NOT)
                if !self.nounate && !self.unate_ok(slots, univ, nm) {
                    self.nunate += 1;
                    continue;
                }
                self.nmain += 1;
                let tm0 = Instant::now();
                if nm == 1 && !self.nohole {
                    // exactly one NOT in the main tree: it is NOT(g) with g a NOT-free subtree over S1, inside a
                    // NOT-free context.  (1) monotone DP for g at parity 1 (no NOT inside);  (2) per surviving g:
                    // exact top test (all slots outside S1 are positive in the context: pairs not UP-separated by
                    // them must be DOWN-separated by g), then a NOT-free main DP over (univ \ S1) + {hole = NOT g}.
                    let mm = maxsize + nm as i64; // main slots + main NOTs <= mm
                    let res = self.main_hole(slots, univ, var_all, nb, mm, s, chosen);
                    self.tmain += tm0.elapsed().as_secs_f64();
                    self.tmain1 += tm0.elapsed().as_secs_f64();
                    self.nmain1 += 1;
                    if res.is_some() {
                        return res;
                    }
                    continue;
                }
                let t = Rc::new(self.tree_dp(slots, univ, var_all, true, 0, nm, Some(nm), nb, maxsize as usize, None));
                self.tmain += tm0.elapsed().as_secs_f64();
                if nm > 0 {
                    self.tmain1 += tm0.elapsed().as_secs_f64();
                    self.nmain1 += 1;
                }
                for (&key, list) in t.iter() {
                    let (ss, d, pi) = key;
                    if d as usize == nm && pi == 0 && popc(ss) + used + used_n + nm <= k + 1 + s && list.iter().any(|&(x, _)| x == self.f) {
                        chosen.push((key, self.f, t.clone()));
                        let g = self.build(slots, chosen);
                        chosen.pop();
                        return Some(g);
                    }
                }
            }
            return None;
        }
        let prev_copies: u32 = if j >= 1 {
            let pj = slots.len() - (phis[j - 1] + 1);
            (((1u64 << (phis[j - 1] + 1)) - 1) << pj) as u32
        } else {
            0
        };
        let nmax = nb - used_n;
        // (slots + NOTs) of this tree <= k + 1 + s - used - used_n - 2 (later shared) - 1 (main)
        let budget = (k + 1 + s) as i64 - (used + used_n) as i64 - 2 * (s - j - 1) as i64 - 1;
        if budget < 2 {
            return None;
        }
        let sigs = self.sigs.clone();
        for sig in sigs {
            if sig == 1 && nmax == 0 {
                continue;
            }
            // first shared tree over the input slots of this dup multiset (cached; also the reuse base)
            let ts0 = Instant::now();
            let key0 = (dup.to_vec(), sig, nb);
            let t0: Rc<Tree> = if let Some(t) = cache.get(&key0) {
                t.clone()
            } else {
                let nin_slots = self.nin + dup.len();
                let u0 = ((1u64 << nin_slots) - 1) as u32;
                let t = Rc::new(self.tree_dp(&slots[..nin_slots], u0, var_all, false, sig, nb, None, nb, k + 1, None));
                cache.insert(key0, t.clone());
                t
            };
            let tree: Rc<Tree> = if j == 0 {
                t0
            } else if self.noreuse {
                Rc::new(self.tree_dp(slots, univ, var_all, false, sig, nmax, None, nb, budget as usize, None))
            } else {
                Rc::new(self.tree_dp(slots, univ, var_all, false, sig, nmax, None, nb, budget as usize, Some(&t0)))
            };
            self.tshared += ts0.elapsed().as_secs_f64();
            let mut cands: Vec<(Key, u64)> = vec![];
            for (&key, list) in tree.iter() {
                let (ss, d, pi) = key;
                if pi != 0 || (popc(ss) < 2 && d == 0) {
                    continue;
                }
                if (popc(ss) + d as usize) as i64 > budget {
                    continue;
                }
                if sig == 1 && nmax < d as usize + 1 {
                    continue;
                }
                for &(t, _) in list {
                    if t == self.f || self.intab.contains(&t) {
                        continue;
                    }
                    cands.push((key, t));
                }
            }
            cands.sort();
            self.ncand[sig as usize] += cands.len() as u64;
            let stab: Vec<Vec<usize>> = if j == 0 {
                self.group.iter().filter(|(ip, _)| {
                    let mut im: Vec<usize> = dup.iter().map(|&v| ip[v]).collect();
                    im.sort();
                    im == dup
                }).map(|(_, cp)| cp.clone()).collect()
            } else {
                vec![]
            };
            for (key, t) in cands {
                let (ss, d, _) = key;
                if j == 0 && stab.iter().any(|cp| apply_cells(t, cp) < t) {
                    continue;
                }
                if j >= 1 && ss & prev_copies == 0 && !(chosen[chosen.len() - 1].1 < t) {
                    continue;
                }
                let mut nslots = slots.to_vec();
                let base = nslots.len();
                for _ in 0..phis[j] + 1 {
                    nslots.push(Slot { kind: 1, id: j, t, sig });
                }
                assert!(nslots.len() <= 32);
                let nuniv = (univ & !ss) | ((((1u64 << (phis[j] + 1)) - 1) << base) as u32);
                chosen.push((key, t, tree.clone()));
                let res = self.place(k, &nslots, var_all, phis, nb, j + 1, nuniv, chosen, used + popc(ss), used_n + d as usize, dup, cache);
                chosen.pop();
                if res.is_some() {
                    return res;
                }
            }
        }
        None
    }

    fn build(&self, slots: &[Slot], trees: &[(Key, u64, Rc<Tree>)]) -> Vec<(u8, usize, usize)> {
        let nin = self.nin;
        let mut gates: Vec<(u8, usize, usize)> = vec![];
        let mut shared: HashMap<usize, usize> = HashMap::default();
        fn emit(t: &Tree, key: Key, x: u64, slots: &[Slot], shared: &HashMap<usize, usize>, gates: &mut Vec<(u8, usize, usize)>, nin: usize) -> usize {
            let bp = t[&key].iter().find(|e| e.0 == x).unwrap().1;
            match bp {
                Bp::Leaf(i) => {
                    if slots[i].kind == 0 { slots[i].id } else { shared[&slots[i].id] }
                }
                Bp::Op(or, a, g, b, h) => {
                    let na = emit(t, a, g, slots, shared, gates, nin);
                    let nb = emit(t, b, h, slots, shared, gates, nin);
                    gates.push((if or { b'O' } else { b'A' }, na, nb));
                    nin + gates.len() - 1
                }
                Bp::Not(a, g) => {
                    let na = emit(t, a, g, slots, shared, gates, nin);
                    gates.push((b'N', na, 0));
                    nin + gates.len() - 1
                }
            }
        }
        for (j, (key, x, t)) in trees[..trees.len() - 1].iter().enumerate() {
            let n = emit(t, *key, *x, slots, &shared, &mut gates, nin);
            shared.insert(j, n);
        }
        let (key, x, t) = &trees[trees.len() - 1];
        let out = emit(t, *key, *x, slots, &shared, &mut gates, nin);
        let mut need = vec![false; nin + gates.len()];
        need[out] = true;
        for i in (0..gates.len()).rev() {
            if need[nin + i] {
                need[gates[i].1] = true;
                if gates[i].0 != b'N' {
                    need[gates[i].2] = true;
                }
            }
        }
        let mut remap: Vec<usize> = (0..nin + gates.len()).collect();
        let mut og = vec![];
        for i in 0..gates.len() {
            if need[nin + i] {
                let (op, a, b) = gates[i];
                og.push((op, remap[a], if op == b'N' { 0 } else { remap[b] }));
                remap[nin + i] = nin + og.len() - 1;
            }
        }
        og
    }

    fn check(&self, g: &[(u8, usize, usize)]) -> bool {
        for u in 0..self.r {
            for v in 0..self.q {
                let mut val: Vec<bool> = (0..self.r).map(|i| i == u).chain((0..self.q).map(|j| j == v)).collect();
                for &(op, a, b) in g {
                    let x = match op {
                        b'A' => val[a] && val[b],
                        b'O' => val[a] || val[b],
                        _ => !val[a],
                    };
                    val.push(x);
                }
                if *val.last().unwrap() != (self.f >> (u * self.q + v) & 1 == 1) {
                    return false;
                }
            }
        }
        true
    }

    fn fmt(&self, g: &[(u8, usize, usize)]) -> String {
        let mut nm: Vec<String> = (0..self.r).map(|i| format!("x{}", i)).chain((0..self.q).map(|j| format!("y{}", j))).collect();
        let mut out = vec![];
        for (i, &(op, a, b)) in g.iter().enumerate() {
            match op {
                b'N' => out.push(format!("g{}=NOT({})", i, nm[a])),
                _ => out.push(format!("g{}={}({},{})", i, if op == b'A' { "AND" } else { "OR" }, nm[a], nm[b])),
            }
            nm.push(format!("g{}", i));
        }
        out.join(";")
    }
}

fn threshold_grid(t: &[usize]) -> u64 {
    let n = t.len();
    let mut a = 0u64;
    for u in 0..n {
        for v in 0..n {
            if (0..=u).filter(|&i| t[i] <= v).count() % 2 == 1 {
                a |= 1u64 << (u * n + v);
            }
        }
    }
    a
}

fn solve(r: usize, q: usize, f: u64, ks: usize, km: usize, verbose: bool) -> (Option<usize>, String) {
    let mut c = Ctx::new(r, q, f);
    if c.intab.contains(&f) {
        return (Some(0), "-".into());
    }
    if c.intab.contains(&(c.full & !f)) {
        return (Some(1), "NOT".into());
    }
    for k in ks.max(1)..=km {
        let t0 = Instant::now();
        let g = c.level(k);
        if verbose {
            eprintln!("LEVEL k={} {} {:.3}s autos={}  runs={} entries={} cand(+,-,*)={:?} mainruns={} unateprune={} tmain={:.3} (nm>0: {:.3} in {}; hole g={} ctx={}) tshared={:.3}", k, if g.is_some() { "SAT" } else { "UNSAT" },
                      t0.elapsed().as_secs_f64(), c.group.len(), c.nruns, c.nent, c.ncand, c.nmain, c.nunate, c.tmain, c.tmain1, c.nmain1, c.nhole_g, c.nhole_ctx, c.tshared);
        }
        if let Some(g) = g {
            assert!(g.len() <= k, "circuit too large");
            assert!(c.check(&g), "circuit check failed");
            return (Some(g.len()), c.fmt(&g));
        }
    }
    (None, "-".into())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t0 = Instant::now();
    if a[1] == "batch" {
        use std::io::BufRead;
        for line in std::io::stdin().lock().lines() {
            let line = line.unwrap();
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 3 {
                continue;
            }
            let (r, q) = (f[0].parse().unwrap(), f[1].parse().unwrap());
            let h = u64::from_str_radix(f[2], 16).unwrap();
            let t1 = Instant::now();
            let (c, _) = solve(r, q, h, 0, 40, false);
            println!("{} {} {} {} {:.4}", r, q, f[2], c.map(|x| x.to_string()).unwrap_or("?".into()), t1.elapsed().as_secs_f64());
        }
        return;
    }
    let (r, q, f, ks, km) = if a[1] == "c" {
        let t: Vec<usize> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
        (t.len(), t.len(), threshold_grid(&t), a[3].parse().unwrap(), a[4].parse().unwrap())
    } else {
        (a[1].parse().unwrap(), a[2].parse().unwrap(), u64::from_str_radix(&a[3], 16).unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap())
    };
    let (c, circ) = solve(r, q, f, ks, km, true);
    println!("RESULT c {} {} {:x} value={} time={:.3} {}", r, q, f, c.map(|x| x.to_string()).unwrap_or("None".into()),
             t0.elapsed().as_secs_f64(), circ);
}
