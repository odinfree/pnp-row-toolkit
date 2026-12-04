// Upper-bound search (CGP, (1+lambda)-ES with neutral drift) for r x q grids on the one-hot promise.
// Usage: cgp <m|c> <r> <q> <listfile> <secs_per_grid> <stop_at> <genes> <threads> <seed>
//   m: monotone AND/OR circuits (fan-in 2).  c: AND/OR/NOT circuits, every gate (NOT too) costs 1.
// env SEEDS=file: per-grid seed circuits (lines hex<TAB>...<TAB>circuit), used as restart parents in 2 of 3 restarts.
// Circuit tokens: "Aa,b" "Oa,b" "Na"; nodes 0..r-1 = x, r..r+q-1 = y, then gates; last gate = output.
// listfile: lines "hex ..." (first field hex, bit u*q+v = cell (u,v)).
// Output per grid: hex \t best_size \t secs \t circuit (gates "A a b"/"O a b", 0..r-1 = x, r..r+q-1 = y, then gates; last gate = output)
// Every reported circuit is re-evaluated on all cells before printing.
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) as usize * n) >> 32
    }
}

#[derive(Clone)]
struct Geno {
    op: Vec<u8>,
    a: Vec<u16>,
    b: Vec<u16>,
    out: u16,
}

struct Prob {
    r: usize,
    q: usize,
    l: usize, // leaves
    leaf: Vec<u64>,
    target: u64,
    mask: u64,
}

fn eval(p: &Prob, g: &Geno, val: &mut [u64]) -> u64 {
    let l = p.l;
    for i in 0..g.op.len() {
        let x = val[g.a[i] as usize];
        let y = val[g.b[i] as usize];
        val[l + i] = match g.op[i] { 0 => x & y, 1 => x | y, _ => !x };
    }
    val[g.out as usize]
}

fn active(p: &Prob, g: &Geno, act: &mut [bool]) -> usize {
    let l = p.l;
    for x in act.iter_mut() {
        *x = false;
    }
    let o = g.out as usize;
    if o < l {
        return 0;
    }
    act[o] = true;
    let mut cnt = 0;
    for j in (l..l + g.op.len()).rev() {
        if act[j] {
            cnt += 1;
            let i = j - l;
            act[g.a[i] as usize] = true;
            if g.op[i] != 2 { act[g.b[i] as usize] = true; }
        }
    }
    cnt
}

fn fitness(p: &Prob, g: &Geno, val: &mut [u64], act: &mut [bool]) -> (usize, usize) {
    let o = eval(p, g, val);
    let err = ((o ^ p.target) & p.mask).count_ones() as usize;
    let sz = active(p, g, act);
    let w = unsafe { WERR };
    (err * w + sz, err)
}
static mut WERR: usize = 1000;
static mut STALLMAX: u64 = 400000;
static mut ALLOWNOT: bool = false;
static mut STALLSMALL: u64 = 50000;
fn allow_not() -> bool { unsafe { ALLOWNOT } }

// seed for the complement: build a seed for NOT(target), then append a NOT gate
fn seed_not(p: &Prob, ng: usize, rng: &mut Rng, side: usize) -> Geno {
    let pc = Prob { r: p.r, q: p.q, l: p.l, leaf: p.leaf.clone(), target: !p.target & p.mask, mask: p.mask };
    let mut g = seed_geno(&pc, ng, rng, side);
    let k = g.out as usize + 1 - p.l;
    if k >= ng { return g; }
    g.op[k] = 2; g.a[k] = g.out; g.b[k] = g.out; g.out = (p.l + k) as u16;
    g
}

fn seed_cnf(p: &Prob, ng: usize, rng: &mut Rng, side: usize) -> Geno {
    // CNF: AND over rows u (side 0) of (X_{rows != u} OR Y_{N(u)}); side 1 transposed
    let mut g = random_geno(p, ng, rng);
    let r = p.r; let q = p.q; let l = p.l;
    let (na, nb) = if side == 0 { (r, q) } else { (q, r) };
    let mut k = 0usize;
    let mut clauses = vec![];
    let aleaf = |u: usize| -> usize { if side == 0 { u } else { r + u } };
    let bleaf = |v: usize| -> usize { if side == 0 { r + v } else { v } };
    for u in 0..na {
        let mut lits: Vec<usize> = (0..na).filter(|&w| w != u).map(aleaf).collect();
        for v in 0..nb {
            let (uu, vv) = if side == 0 { (u, v) } else { (v, u) };
            if p.target >> (uu * q + vv) & 1 == 1 { lits.push(bleaf(v)); }
        }
        for i in (1..lits.len()).rev() { let j = rng.below(i + 1); lits.swap(i, j); }
        let mut cur = lits[0];
        for &x in &lits[1..] { g.op[k] = 1; g.a[k] = cur as u16; g.b[k] = x as u16; cur = l + k; k += 1; }
        clauses.push(cur);
    }
    let mut cur = clauses[0];
    for &t in &clauses[1..] { g.op[k] = 0; g.a[k] = cur as u16; g.b[k] = t as u16; cur = l + k; k += 1; }
    g.out = cur as u16;
    g
}

fn seed_geno(p: &Prob, ng: usize, rng: &mut Rng, side: usize) -> Geno {
    // DNF: OR over rows u (side 0) or columns (side 1) of (line AND OR-of-neighbours)
    let mut g = random_geno(p, ng, rng);
    let r = p.r; let q = p.q;
    if side >= 2 { return seed_cnf(p, ng, rng, side - 2); }
    let (na, nb) = if side == 0 { (r, q) } else { (q, r) };
    let mut k = 0usize;
    let l = p.l;
    let mut terms = vec![];
    let mut order: Vec<usize> = (0..na).collect();
    // shuffle
    for i in (1..order.len()).rev() { let j = rng.below(i + 1); order.swap(i, j); }
    for &u in &order {
        let nb_list: Vec<usize> = (0..nb).filter(|&v| {
            let (uu, vv) = if side == 0 { (u, v) } else { (v, u) };
            p.target >> (uu * q + vv) & 1 == 1
        }).collect();
        if nb_list.is_empty() { continue; }
        let leaf_of = |v: usize| -> usize { if side == 0 { r + v } else { v } };
        let line = if side == 0 { u } else { r + u };
        let mut cur = leaf_of(nb_list[0]);
        for &v in &nb_list[1..] {
            g.op[k] = 1; g.a[k] = cur as u16; g.b[k] = leaf_of(v) as u16; cur = l + k; k += 1;
        }
        g.op[k] = 0; g.a[k] = line as u16; g.b[k] = cur as u16; terms.push(l + k); k += 1;
    }
    let mut cur = terms[0];
    for &t in &terms[1..] {
        g.op[k] = 1; g.a[k] = cur as u16; g.b[k] = t as u16; cur = l + k; k += 1;
    }
    g.out = cur as u16;
    g
}

fn random_geno(p: &Prob, ng: usize, rng: &mut Rng) -> Geno {
    let mut g = Geno { op: vec![0; ng], a: vec![0; ng], b: vec![0; ng], out: (p.l + ng - 1) as u16 };
    for i in 0..ng {
        g.op[i] = if allow_not() { rng.below(3) as u8 } else { (rng.next() & 1) as u8 };
        g.a[i] = rng.below(p.l + i) as u16;
        g.b[i] = rng.below(p.l + i) as u16;
    }
    g
}

fn mutate(p: &Prob, g: &mut Geno, rng: &mut Rng, act: &[bool]) {
    let ng = g.op.len();
    let l = p.l;
    // mutate genes until an active one changes
    loop {
        let k = rng.below(3 * ng + 1);
        if k == 3 * ng {
            g.out = (l + rng.below(ng)) as u16;
            return;
        }
        let i = k / 3;
        let was_active = act[l + i];
        match k % 3 {
            0 => { if allow_not() { g.op[i] = ((g.op[i] as usize + 1 + rng.below(2)) % 3) as u8 } else { g.op[i] ^= 1 } }
            1 => g.a[i] = rng.below(l + i) as u16,
            _ => g.b[i] = rng.below(l + i) as u16,
        }
        if was_active {
            return;
        }
    }
}

fn circ_string(p: &Prob, g: &Geno) -> (String, usize) {
    // extract active gates, renumber
    let l = p.l;
    let mut act = vec![false; l + g.op.len()];
    active(p, g, &mut act);
    let mut map = vec![usize::MAX; l + g.op.len()];
    for i in 0..l {
        map[i] = i;
    }
    let mut parts = vec![];
    let mut next = l;
    for j in l..l + g.op.len() {
        if act[j] {
            let i = j - l;
            parts.push(if g.op[i] == 2 { format!("N{}", map[g.a[i] as usize]) } else { format!(
                "{}{},{}",
                if g.op[i] == 0 { "A" } else { "O" },
                map[g.a[i] as usize],
                map[g.b[i] as usize]
            ) });
            map[j] = next;
            next += 1;
        }
    }
    (parts.join(" "), parts.len())
}

fn verify(p: &Prob, s: &str) -> bool {
    let mut val = p.leaf.clone();
    for t in s.split_whitespace() {
        let (o, rest) = t.split_at(1);
        let ab: Vec<usize> = rest.split(',').map(|x| x.parse().unwrap()).collect();
        let v = if o == "A" { val[ab[0]] & val[ab[1]] } else if o == "O" { val[ab[0]] | val[ab[1]] } else { !val[ab[0]] };
        val.push(v);
    }
    (val[val.len() - 1] ^ p.target) & p.mask == 0
}

fn geno_from(p: &Prob, ng: usize, rng: &mut Rng, s: &str) -> Geno {
    let mut g = random_geno(p, ng, rng);
    let toks: Vec<&str> = s.split_whitespace().collect();
    let k = toks.len();
    // place the circuit at the END of the genome so that free genes before it can be used? keep at start
    for (i, t) in toks.iter().enumerate() {
        let (o, rest) = t.split_at(1);
        let ab: Vec<usize> = rest.split(',').map(|x| x.parse().unwrap()).collect();
        g.op[i] = if o == "A" { 0 } else if o == "O" { 1 } else { 2 };
        g.a[i] = ab[0] as u16; g.b[i] = *ab.get(1).unwrap_or(&ab[0]) as u16;
    }
    g.out = (p.l + k - 1) as u16;
    g
}

fn solve(p: &Prob, secs: f64, stop_at: usize, ng0: usize, rng: &mut Rng, seeds: &[String]) -> (usize, String) {
    let start = Instant::now();
    let ones = (p.target & p.mask).count_ones() as usize;
    let zeros = (p.r * p.q) - ones;
    let dnf = ones.max(if allow_not() { zeros } else { 0 }) * 2 + p.l + p.r * p.r + p.q * p.q + 2;
    // genes > 0 forces the genome length (seeds that do not fit are skipped); 0 = room for the DNF seeds
    let force = ng0 > 0;
    let mut ng = if force { ng0 } else { dnf + 4 };
    if !force { for sd in seeds { ng = ng.max(sd.split_whitespace().count() + 8); } }
    let seeds: Vec<String> = seeds.iter().filter(|sd| sd.split_whitespace().count() + 1 < ng).cloned().collect();
    let seeds = &seeds[..];
    let mut restart = 0usize;
    let lam = 4;
    let mut val = vec![0u64; p.l + ng];
    val[..p.l].copy_from_slice(&p.leaf);
    let mut act = vec![false; p.l + ng];
    let mut act_c = vec![false; p.l + ng];
    let mut best_sz = usize::MAX;
    let mut best_s = String::new();
    // trivial: if target equals a leaf
    for i in 0..p.l {
        if (p.leaf[i] ^ p.target) & p.mask == 0 {
            return (0, String::new());
        }
    }
    'outer: while start.elapsed().as_secs_f64() < secs {
        restart += 1;
        let nk = if allow_not() { 9 } else { 5 };
        let rk = if allow_not() { restart / 3 + restart } else { restart };
        // c mode: every other restart is a short random genome (18..50 genes) with a short stall limit
        let small = allow_not() && !force && (if seeds.is_empty() { restart % 4 != 0 } else { restart % 3 == 0 });
        let stall_lim = if small { unsafe { STALLSMALL } } else { unsafe { STALLMAX } };
        let mut par = if small { random_geno(p, 18 + rng.below(33), rng) } else if !seeds.is_empty() && (restart % 3 != 0) { let si = rng.below(seeds.len()); geno_from(p, ng, rng, &seeds[si]) } else if rk % nk == 0 { random_geno(p, ng, rng) } else if force && ng < dnf { random_geno(p, ng, rng) } else if rk % nk <= 4 { seed_geno(p, ng, rng, rk % nk - 1) } else { seed_not(p, ng, rng, rk % nk - 5) };
        let mut pf = fitness(p, &par, &mut val, &mut act);
        let mut kids: Vec<Geno> = (0..lam).map(|_| par.clone()).collect();
        let mut stall = 0u64;
        let mut it = 0u64;
        loop {
            it += 1;
            if it & 1023 == 0 && start.elapsed().as_secs_f64() >= secs {
                break 'outer;
            }
            let mut bf = (usize::MAX, usize::MAX);
            let mut bi = 0usize;
            for ci in 0..lam {
                kids[ci].clone_from(&par);
                mutate(p, &mut kids[ci], rng, &act);
                let f = fitness(p, &kids[ci], &mut val, &mut act_c);
                if f < bf {
                    bf = f;
                    bi = ci;
                }
            }
            let f = bf;
            if f < pf {
                stall = 0;
            } else {
                stall += 1;
            }
            if f <= pf {
                std::mem::swap(&mut par, &mut kids[bi]);
                pf = f;
                let sz = active(p, &par, &mut act);
                if pf.1 == 0 && sz < best_sz {
                    let (s, k) = circ_string(p, &par);
                    assert!(verify(p, &s));
                    best_sz = k;
                    best_s = s;
                    if best_sz <= stop_at {
                        break 'outer;
                    }
                }
            }
            if stall > stall_lim {
                break;
            }
        }
    }
    (best_sz, best_s)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 10 { eprintln!("usage: cgp <m|c> <r> <q> <listfile> <secs> <stop_at> <genes> <threads> <seed>"); std::process::exit(2); }
    unsafe { ALLOWNOT = a[1] == "c"; }
    let a: Vec<String> = a[1..].to_vec();
    let r: usize = a[1].parse().unwrap();
    let q: usize = a[2].parse().unwrap();
    let list = std::fs::read_to_string(&a[3]).unwrap();
    let secs: f64 = a[4].parse().unwrap();
    let stop_at: usize = a[5].parse().unwrap();
    let ng: usize = a[6].parse().unwrap();
    let nth: usize = a[7].parse().unwrap();
    let seed: u64 = a[8].parse().unwrap();
    if let Ok(w) = std::env::var("WERR") { unsafe { WERR = w.parse().unwrap(); } }
    let stall_max: u64 = std::env::var("STALL").map(|x| x.parse().unwrap()).unwrap_or(400000);
    unsafe { STALLMAX = stall_max; }
    if let Ok(x) = std::env::var("STALLSMALL") { unsafe { STALLSMALL = x.parse().unwrap(); } }
    let hexes: Vec<String> = list
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split_whitespace().next().unwrap().to_string())
        .collect();
    let mut leaf = vec![];
    for u in 0..r {
        leaf.push(((1u64 << q) - 1) << (u * q));
    }
    for v in 0..q {
        let mut c = 0u64;
        for u in 0..r {
            c |= 1u64 << (u * q + v);
        }
        leaf.push(c);
    }
    let mask = (1u64 << (r * q)) - 1;
    // seeds: env SEEDS=file with lines hex<TAB>size<TAB>...<TAB>circuit (mub output format) or hex<TAB>circuit
    let mut seedmap: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
    if let Ok(f) = std::env::var("SEEDS") {
        for l in std::fs::read_to_string(f).unwrap().lines() {
            let fs: Vec<&str> = l.split('\t').collect();
            if fs.len() < 2 { continue; }
            let c = fs[fs.len() - 1].trim();
            if c.is_empty() || !(c.starts_with('A') || c.starts_with('O') || c.starts_with('N')) { continue; }
            if !allow_not() && c.contains('N') { continue; }
            seedmap.entry(fs[0].to_string()).or_default().push(c.to_string());
        }
    }
    let idx = AtomicUsize::new(0);
    let out = std::sync::Mutex::new(std::io::stdout());
    std::thread::scope(|sc| {
        for t in 0..nth {
            let (hexes, idx, out, leaf, seedmap) = (&hexes, &idx, &out, &leaf, &seedmap);
            sc.spawn(move || {
                let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ (t as u64 + 1) * 0x2545F4914F6CDD1D | 1);
                loop {
                    let i = idx.fetch_add(1, Ordering::Relaxed);
                    if i >= hexes.len() {
                        break;
                    }
                    let target = u64::from_str_radix(&hexes[i], 16).unwrap();
                    let p = Prob { r, q, l: r + q, leaf: leaf.clone(), target, mask };
                    let t0 = Instant::now();
                    let sd: Vec<String> = seedmap.get(&hexes[i]).cloned().unwrap_or_default();
                    let (k, s) = solve(&p, secs, stop_at, ng, &mut rng, &sd);
                    let mut o = out.lock().unwrap();
                    writeln!(o, "{}\t{}\t{:.2}\t{}", hexes[i], k, t0.elapsed().as_secs_f64(), s).unwrap();
                    o.flush().unwrap();
                }
            });
        }
    });

}
