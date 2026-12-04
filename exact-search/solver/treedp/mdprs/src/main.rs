// mdprs: Rust port of mdp.py (exact MONOTONE circuit size on promise grids by a "trees + defects" DP).
// See mdp.py for the method and the soundness argument; this file follows it step by step.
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

const W: usize = 8; // pair masks up to 512 pairs
type PM = [u64; W];
// number of pair-mask words in use for the current grid (all words above it are zero everywhere)
static NW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(W);
#[inline]
fn nw() -> usize {
    NW.load(std::sync::atomic::Ordering::Relaxed)
}

#[derive(Clone, Copy)]
enum Bp {
    Leaf(usize),
    Op(bool, u32, u64, u32, u64), // or?, A, g, B, h
}

type Tree = HashMap<u32, Vec<(u64, Bp)>>;

struct Ctx {
    r: usize,
    q: usize,
    f: u64,
    full: u64,
    nin: usize,
    intab: Vec<u64>,
    pairs: Vec<(u64, u64)>, // (1<<p, 1<<q)
    all: PM,
    inup: Vec<PM>,
    imin: usize,
    upc: HashMap<u64, PM>,
    nruns: u64,
    nent: u64,
    ncov: u64,
    nocov: bool,
    tmain: f64,
    tshared: f64,
}

#[derive(Clone)]
struct Slot {
    kind: u8, // 0 input, 1 shared copy
    id: usize,
    t: u64,
}

fn popc(x: u32) -> usize {
    x.count_ones() as usize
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
        assert!(pairs.len() <= 64 * W, "too many pairs");
        NW.store(pairs.len().div_ceil(64).max(1), std::sync::atomic::Ordering::Relaxed);
        let mut all = [0u64; W];
        for i in 0..pairs.len() {
            all[i / 64] |= 1u64 << (i % 64);
        }
        let rows: Vec<u64> = (0..r).map(|u| (f >> (u * q)) & ((1u64 << q) - 1)).collect();
        let cols: Vec<u64> = (0..q)
            .map(|v| (0..r).fold(0u64, |a, u| a | ((f >> (u * q + v)) & 1) << u))
            .collect();
        let maxun = |vecs: &Vec<u64>| -> usize {
            let mut best = 0;
            for &x in vecs {
                if vecs.iter().any(|&y| x & !y != 0) {
                    continue;
                }
                best = best.max(vecs.iter().filter(|&&y| y == x).count());
            }
            best
        };
        let nin = r + q;
        let imin = nin - maxun(&rows) - maxun(&cols);
        let mut c = Ctx { r, q, f, full, nin, intab: intab.clone(), pairs, all, inup: vec![], imin, upc: HashMap::default(), nruns: 0, nent: 0, ncov: 0, nocov: std::env::var("NOCOV").is_ok(), tmain: 0.0, tshared: 0.0 };
        c.inup = intab.iter().map(|&t| c.upm(t)).collect();
        c
    }

    fn upm(&mut self, t: u64) -> PM {
        if let Some(m) = self.upc.get(&t) {
            return *m;
        }
        let mut m = [0u64; W];
        for (i, &(pp, qq)) in self.pairs.iter().enumerate() {
            if t & pp != 0 && t & qq == 0 {
                m[i / 64] |= 1u64 << (i % 64);
            }
        }
        self.upc.insert(t, m);
        m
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

    fn tree_dp(&mut self, slots: &[Slot], univ: u32, var_all: &[u32], main: bool, maxsize: usize) -> Tree {
        let full = self.full;
        let slotup: Vec<PM> = slots.iter().map(|s| s.t).collect::<Vec<_>>().iter().map(|&t| self.upm(t)).collect();
        let mut filt: HashMap<u32, (u64, u64)> = HashMap::default();
        let mut interval = |s: u32, ctx: &Ctx| -> (u64, u64) {
            if let Some(x) = filt.get(&s) {
                return *x;
            }
            let mut unc = ctx.all;
            if main {
                let mut y = univ & !s;
                while y != 0 {
                    let i = y.trailing_zeros() as usize;
                    y &= y - 1;
                    for w in 0..nw() {
                        unc[w] &= !slotup[i][w];
                    }
                }
            } else {
                for v in 0..ctx.nin {
                    if var_all[v] & !s != 0 {
                        for w in 0..nw() {
                            unc[w] &= !ctx.inup[v][w];
                        }
                    }
                }
            }
            let x = ctx.interval_of(&unc);
            filt.insert(s, x);
            x
        };
        let mut t_map: Tree = HashMap::default();
        let mut bysize: Vec<Vec<u32>> = vec![vec![]; 34];
        let idxs: Vec<usize> = (0..slots.len()).filter(|&i| univ >> i & 1 == 1).collect();
        for &i in &idxs {
            let s = 1u32 << i;
            let t = slots[i].t;
            let (ni, no) = interval(s, self);
            if t & ni == ni && t & no == 0 {
                t_map.insert(s, vec![(t, Bp::Leaf(i))]);
                bysize[1].push(s);
            }
        }
        let m = idxs.len().min(maxsize);
        for size in 2..=m {
            let mut newm: HashMap<u32, HashMap<u64, Bp>> = HashMap::default();
            for a in 1..=size / 2 {
                let la: &Vec<u32> = &bysize[a];
                let lb: &Vec<u32> = &bysize[size - a];
                for &aa in la {
                    for &bb in lb {
                        if aa & bb != 0 || (a == size - a && aa > bb) {
                            continue;
                        }
                        let s = aa | bb;
                        let (ni, no) = interval(s, self);
                        if ni & no != 0 {
                            continue;
                        }
                        let ta = &t_map[&aa];
                        let tb = &t_map[&bb];
                        let ent = newm.entry(s).or_default();
                        for &(g, _) in ta {
                            for &(h, _) in tb {
                                let x = g & h;
                                if x != 0 && x & ni == ni && x & no == 0 {
                                    ent.entry(x).or_insert(Bp::Op(false, aa, g, bb, h));
                                }
                                let x = g | h;
                                if x != full && x & ni == ni && x & no == 0 {
                                    ent.entry(x).or_insert(Bp::Op(true, aa, g, bb, h));
                                }
                            }
                        }
                    }
                }
            }
            for (s, d) in newm {
                if !d.is_empty() {
                    bysize[size].push(s);
                    t_map.insert(s, d.into_iter().collect());
                }
            }
        }
        self.nruns += 1;
        self.nent += t_map.values().map(|v| v.len() as u64).sum::<u64>();
        t_map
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

    fn jobs(&self, k: usize) -> Vec<(Vec<usize>, Vec<usize>)> {
        let mut out = vec![];
        if k + 1 < self.imin {
            return out;
        }
        let dmax = k + 1 - self.imin;
        for d in 0..=dmax {
            for u in 0..=d {
                let mut dup = vec![0usize; u];
                loop {
                    for phis in Ctx::compositions(d - u) {
                        out.push((dup.clone(), phis));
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
        out
    }

    // step 2: one job per (dup, root choice); the skeleton suffixes (phis) are walked as a trie so a shared
    // tree for a prefix is built once for all skeletons that extend it.  root None = only the s=0 skeleton.
    fn jobs2(&self, k: usize) -> Vec<(Vec<usize>, Option<usize>)> {
        let mut out = vec![];
        if k + 1 < self.imin {
            return out;
        }
        let dmax = k + 1 - self.imin;
        for u in 0..=dmax {
            let mut dup = vec![0usize; u];
            loop {
                out.push((dup.clone(), None));
                for p in 1..=dmax - u {
                    out.push((dup.clone(), Some(p)));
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
        out.sort_by_key(|(d, p)| d.len() + p.unwrap_or(0));
        out
    }

    fn covers(&mut self, slots: &[Slot], univ: u32) -> bool {
        let mut m = [0u64; W];
        let mut y = univ;
        while y != 0 {
            let i = y.trailing_zeros() as usize;
            y &= y - 1;
            let u = self.upm(slots[i].t);
            for w in 0..nw() {
                m[w] |= u[w];
            }
        }
        (0..nw()).all(|w| m[w] & self.all[w] == self.all[w])
    }

    fn skeleton2(&mut self, k: usize, dup: &[usize], root: Option<usize>, cache: &mut HashMap<Vec<usize>, Rc<Tree>>) -> Option<Vec<(u8, usize, usize)>> {
        let mut slots: Vec<Slot> = (0..self.nin).map(|v| Slot { kind: 0, id: v, t: self.intab[v] }).collect();
        for &v in dup {
            slots.push(Slot { kind: 0, id: v, t: self.intab[v] });
        }
        let mut var_all = vec![0u32; self.nin];
        for (i, s) in slots.iter().enumerate() {
            var_all[s.id] |= 1 << i;
        }
        let univ = ((1u64 << slots.len()) - 1) as u32;
        let dmax = k + 1 - self.imin;
        let rem = dmax - dup.len();
        let mut chosen: Vec<(u32, u64, Rc<Tree>)> = vec![];
        let mut prefix: Vec<usize> = vec![];
        self.trie(k, &slots, &var_all, &mut prefix, rem, true, root, univ, &mut chosen, 0, dup, cache)
    }

    #[allow(clippy::too_many_arguments)]
    fn trie(&mut self, k: usize, slots: &[Slot], var_all: &[u32], prefix: &mut Vec<usize>, rem: usize, at_root: bool,
            root: Option<usize>, univ: u32, chosen: &mut Vec<(u32, u64, Rc<Tree>)>, used: usize, dup: &[usize],
            cache: &mut HashMap<Vec<usize>, Rc<Tree>>) -> Option<Vec<(u8, usize, usize)>> {
        let j = prefix.len();
        if !self.nocov && !self.covers(slots, univ) {
            self.ncov += 1;
            return None;
        }
        let may_end = !at_root || root.is_none();
        let may_ext = if at_root { root.is_some() } else { rem > 0 };
        let budget = k as i64 + 1 + j as i64 - used as i64; // main maxsize if s=j; shared maxsize if s=j+1
        if may_end && budget >= 1 {
            let t0 = Instant::now();
            let t = Rc::new(self.tree_dp(slots, univ, var_all, true, budget as usize));
            self.tmain += t0.elapsed().as_secs_f64();
            for (&ss, list) in t.iter() {
                if (popc(ss) as i64) <= budget && list.iter().any(|&(x, _)| x == self.f) {
                    chosen.push((ss, self.f, t.clone()));
                    let g = self.build(slots, chosen);
                    chosen.pop();
                    return Some(g);
                }
            }
        }
        if !may_ext || budget < 2 {
            return None;
        }
        let t0 = Instant::now();
        let tree: Rc<Tree> = if j == 0 {
            if let Some(t) = cache.get(dup) {
                t.clone()
            } else {
                let t = Rc::new(self.tree_dp(slots, univ, var_all, false, k + 1));
                cache.insert(dup.to_vec(), t.clone());
                t
            }
        } else {
            Rc::new(self.tree_dp(slots, univ, var_all, false, budget as usize))
        };
        self.tshared += t0.elapsed().as_secs_f64();
        let prev_copies: u32 = if j >= 1 {
            let pj = slots.len() - (prefix[j - 1] + 1);
            (((1u64 << (prefix[j - 1] + 1)) - 1) << pj) as u32
        } else {
            0
        };
        let mut cands: Vec<(u32, u64)> = vec![];
        for (&ss, list) in tree.iter() {
            if popc(ss) >= 2 && (popc(ss) as i64) <= budget {
                for &(t, _) in list {
                    cands.push((ss, t));
                }
            }
        }
        cands.sort();
        let plist: Vec<usize> = if at_root { vec![root.unwrap()] } else { (1..=rem).collect() };
        for (ss, t) in cands {
            let ns = popc(ss);
            if j >= 1 && ss & prev_copies == 0 && !(chosen[chosen.len() - 1].1 < t) {
                continue;
            }
            for &p in &plist {
                let mut nslots = slots.to_vec();
                let base = nslots.len();
                for _ in 0..p + 1 {
                    nslots.push(Slot { kind: 1, id: j, t });
                }
                assert!(nslots.len() <= 32);
                let nuniv = (univ & !ss) | ((((1u64 << (p + 1)) - 1) << base) as u32);
                chosen.push((ss, t, tree.clone()));
                prefix.push(p);
                let res = self.trie(k, &nslots, var_all, prefix, rem - p, false, None, nuniv, chosen, used + ns, dup, cache);
                prefix.pop();
                chosen.pop();
                if res.is_some() {
                    return res;
                }
            }
        }
        None
    }

    fn level(&mut self, k: usize) -> Option<Vec<(u8, usize, usize)>> {
        if std::env::var("OLDSKEL").is_ok() {
            return self.level_old(k);
        }
        let jobs = self.jobs2(k);
        let threads: usize = std::env::var("THREADS").ok().and_then(|x| x.parse().ok()).unwrap_or(1);
        if threads <= 1 {
            let mut cache: HashMap<Vec<usize>, Rc<Tree>> = HashMap::default();
            for (dup, root) in &jobs {
                if let Some(g) = self.skeleton2(k, dup, *root, &mut cache) {
                    return Some(g);
                }
            }
            return None;
        }
        use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
        use std::sync::{Arc, Mutex};
        let jobs = Arc::new(jobs);
        let next = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let runs = Arc::new(AtomicU64::new(0));
        let ents = Arc::new(AtomicU64::new(0));
        let res: Arc<Mutex<Option<Vec<(u8, usize, usize)>>>> = Arc::new(Mutex::new(None));
        let (r, q, f) = (self.r, self.q, self.f);
        let mut hs = vec![];
        for _ in 0..threads {
            let (jobs, next, stop, res, runs, ents) = (jobs.clone(), next.clone(), stop.clone(), res.clone(), runs.clone(), ents.clone());
            hs.push(std::thread::spawn(move || {
                let mut c = Ctx::new(r, q, f);
                let mut cache: HashMap<Vec<usize>, Rc<Tree>> = HashMap::default();
                loop {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= jobs.len() {
                        break;
                    }
                    let (dup, root) = &jobs[i];
                    if let Some(g) = c.skeleton2(k, dup, *root, &mut cache) {
                        let mut lock = res.lock().unwrap();
                        if lock.is_none() {
                            *lock = Some(g);
                        }
                        stop.store(true, Ordering::Relaxed);
                        break;
                    }
                }
                runs.fetch_add(c.nruns, Ordering::Relaxed);
                ents.fetch_add(c.nent, Ordering::Relaxed);
            }));
        }
        for h in hs {
            h.join().unwrap();
        }
        self.nruns += runs.load(Ordering::Relaxed);
        self.nent += ents.load(Ordering::Relaxed);
        let out = res.lock().unwrap().clone();
        out
    }

    fn level_old(&mut self, k: usize) -> Option<Vec<(u8, usize, usize)>> {
        let jobs = self.jobs(k);
        let threads: usize = std::env::var("THREADS").ok().and_then(|x| x.parse().ok()).unwrap_or(1);
        if threads <= 1 {
            let mut cache: HashMap<Vec<usize>, Rc<Tree>> = HashMap::default();
            for (dup, phis) in &jobs {
                if let Some(g) = self.skeleton(k, dup, phis, &mut cache) {
                    return Some(g);
                }
            }
            return None;
        }
        use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
        use std::sync::{Arc, Mutex};
        let jobs = Arc::new(jobs);
        let next = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let runs = Arc::new(AtomicU64::new(0));
        let ents = Arc::new(AtomicU64::new(0));
        let res: Arc<Mutex<Option<Vec<(u8, usize, usize)>>>> = Arc::new(Mutex::new(None));
        let (r, q, f) = (self.r, self.q, self.f);
        let mut hs = vec![];
        for _ in 0..threads {
            let (jobs, next, stop, res, runs, ents) = (jobs.clone(), next.clone(), stop.clone(), res.clone(), runs.clone(), ents.clone());
            hs.push(std::thread::spawn(move || {
                let mut c = Ctx::new(r, q, f);
                let mut cache: HashMap<Vec<usize>, Rc<Tree>> = HashMap::default();
                loop {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= jobs.len() {
                        break;
                    }
                    let (dup, phis) = &jobs[i];
                    if let Some(g) = c.skeleton(k, dup, phis, &mut cache) {
                        let mut lock = res.lock().unwrap();
                        if lock.is_none() {
                            *lock = Some(g);
                        }
                        stop.store(true, Ordering::Relaxed);
                        break;
                    }
                }
                runs.fetch_add(c.nruns, Ordering::Relaxed);
                ents.fetch_add(c.nent, Ordering::Relaxed);
            }));
        }
        for h in hs {
            h.join().unwrap();
        }
        self.nruns += runs.load(Ordering::Relaxed);
        self.nent += ents.load(Ordering::Relaxed);
        let out = res.lock().unwrap().clone();
        out
    }

    fn skeleton(&mut self, k: usize, dup: &[usize], phis: &[usize], cache: &mut HashMap<Vec<usize>, Rc<Tree>>) -> Option<Vec<(u8, usize, usize)>> {
        let mut slots: Vec<Slot> = (0..self.nin).map(|v| Slot { kind: 0, id: v, t: self.intab[v] }).collect();
        for &v in dup {
            slots.push(Slot { kind: 0, id: v, t: self.intab[v] });
        }
        let mut var_all = vec![0u32; self.nin];
        for (i, s) in slots.iter().enumerate() {
            var_all[s.id] |= 1 << i;
        }
        let univ = ((1u64 << slots.len()) - 1) as u32;
        let mut chosen: Vec<(u32, u64, Rc<Tree>)> = vec![];
        self.place(k, &slots, &var_all, phis, 0, univ, &mut chosen, 0, dup, cache)
    }

    #[allow(clippy::too_many_arguments)]
    fn place(&mut self, k: usize, slots: &[Slot], var_all: &[u32], phis: &[usize], j: usize, univ: u32,
             chosen: &mut Vec<(u32, u64, Rc<Tree>)>, used: usize, dup: &[usize],
             cache: &mut HashMap<Vec<usize>, Rc<Tree>>) -> Option<Vec<(u8, usize, usize)>> {
        let s = phis.len();
        if j == s {
            let maxsize = k + 1 + s - used;
            let t = Rc::new(self.tree_dp(slots, univ, var_all, true, maxsize));
            for (&ss, list) in t.iter() {
                if popc(ss) + used <= k + 1 + s && list.iter().any(|&(x, _)| x == self.f) {
                    chosen.push((ss, self.f, t.clone()));
                    let g = self.build(slots, chosen);
                    chosen.pop();
                    return Some(g);
                }
            }
            return None;
        }
        let tree: Rc<Tree> = if j == 0 {
            if let Some(t) = cache.get(dup) {
                t.clone()
            } else {
                let t = Rc::new(self.tree_dp(slots, univ, var_all, false, k + 1));
                cache.insert(dup.to_vec(), t.clone());
                t
            }
        } else {
            let ms = (k + 2 + 2 * j) as i64 - s as i64 - used as i64;
            if ms < 2 {
                return None;
            }
            Rc::new(self.tree_dp(slots, univ, var_all, false, ms as usize))
        };
        let prev_copies: u32 = if j >= 1 {
            let pj = slots.len() - (phis[j - 1] + 1);
            (((1u64 << (phis[j - 1] + 1)) - 1) << pj) as u32
        } else {
            0
        };
        let mut cands: Vec<(u32, u64)> = vec![];
        for (&ss, list) in tree.iter() {
            if popc(ss) >= 2 {
                for &(t, _) in list {
                    cands.push((ss, t));
                }
            }
        }
        cands.sort();
        for (ss, t) in cands {
            let ns = popc(ss);
            if (used + ns + 2 * (s - j - 1)) as i64 - s as i64 > k as i64 {
                continue;
            }
            if j >= 1 && ss & prev_copies == 0 && !(chosen[chosen.len() - 1].1 < t) {
                continue;
            }
            let mut nslots = slots.to_vec();
            let base = nslots.len();
            for _ in 0..phis[j] + 1 {
                nslots.push(Slot { kind: 1, id: j, t });
            }
            assert!(nslots.len() <= 32);
            let nuniv = (univ & !ss) | ((((1u64 << (phis[j] + 1)) - 1) << base) as u32);
            chosen.push((ss, t, tree.clone()));
            let res = self.place(k, &nslots, var_all, phis, j + 1, nuniv, chosen, used + ns, dup, cache);
            chosen.pop();
            if res.is_some() {
                return res;
            }
        }
        None
    }

    fn build(&self, slots: &[Slot], trees: &[(u32, u64, Rc<Tree>)]) -> Vec<(u8, usize, usize)> {
        let nin = self.nin;
        let mut gates: Vec<(u8, usize, usize)> = vec![];
        let mut shared: HashMap<usize, usize> = HashMap::default();
        fn emit(t: &Tree, s: u32, x: u64, slots: &[Slot], shared: &HashMap<usize, usize>, gates: &mut Vec<(u8, usize, usize)>, nin: usize) -> usize {
            let bp = t[&s].iter().find(|e| e.0 == x).unwrap().1;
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
            }
        }
        for (j, (s, x, t)) in trees[..trees.len() - 1].iter().enumerate() {
            let n = emit(t, *s, *x, slots, &shared, &mut gates, nin);
            shared.insert(j, n);
        }
        let (s, x, t) = &trees[trees.len() - 1];
        let out = emit(t, *s, *x, slots, &shared, &mut gates, nin);
        let mut need = vec![false; nin + gates.len()];
        need[out] = true;
        for i in (0..gates.len()).rev() {
            if need[nin + i] {
                need[gates[i].1] = true;
                need[gates[i].2] = true;
            }
        }
        let mut remap: Vec<usize> = (0..nin + gates.len()).collect();
        let mut og = vec![];
        for i in 0..gates.len() {
            if need[nin + i] {
                let (op, a, b) = gates[i];
                og.push((op, remap[a], remap[b]));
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
                    let x = if op == b'A' { val[a] && val[b] } else { val[a] || val[b] };
                    val.push(x);
                }
                let want = self.f >> (u * self.q + v) & 1 == 1;
                if *val.last().unwrap() != want {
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
            out.push(format!("g{}={}({},{})", i, if op == b'A' { "AND" } else { "OR" }, nm[a], nm[b]));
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

// returns (m or None, circuit, total secs)
fn solve(r: usize, q: usize, f: u64, ks: usize, km: usize, verbose: bool) -> (Option<usize>, String) {
    let mut c = Ctx::new(r, q, f);
    if c.intab.contains(&f) {
        return (Some(0), "-".into());
    }
    for k in ks.max(1)..=km {
        let t0 = Instant::now();
        let g = c.level(k);
        if verbose {
            eprintln!("LEVEL k={} {} {:.3}s runs={} entries={} covprune={} tmain={:.3} tshared={:.3}", k, if g.is_some() { "SAT" } else { "UNSAT" },
                      t0.elapsed().as_secs_f64(), c.nruns, c.nent, c.ncov, c.tmain, c.tshared);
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
            let (r, q) = (f[1 - 1].parse().unwrap(), f[1].parse().unwrap());
            let h = u64::from_str_radix(f[2], 16).unwrap();
            let t1 = Instant::now();
            let (m, _) = solve(r, q, h, 0, 40, false);
            println!("{} {} {} {} {:.4}", r, q, f[2], m.map(|x| x.to_string()).unwrap_or("?".into()), t1.elapsed().as_secs_f64());
        }
        return;
    }
    let (r, q, f, ks, km) = if a[1] == "m" {
        let t: Vec<usize> = a[2].split(',').map(|x| x.parse().unwrap()).collect();
        (t.len(), t.len(), threshold_grid(&t), a[3].parse().unwrap(), a[4].parse().unwrap())
    } else {
        (a[1].parse().unwrap(), a[2].parse().unwrap(), u64::from_str_radix(&a[3], 16).unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap())
    };
    let (m, circ) = solve(r, q, f, ks, km, true);
    println!("RESULT m {} {} {:x} value={} time={:.3} {}", r, q, f, m.map(|x| x.to_string()).unwrap_or("None".into()),
             t0.elapsed().as_secs_f64(), circ);
}
