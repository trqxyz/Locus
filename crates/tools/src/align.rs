use pdx::tree::*;
use std::collections::HashMap;

/// Infers binary token names by aligning a binary save with a text save of the same game.
pub struct Aligner {
    map: HashMap<u16, String>,
    conf: HashMap<u16, (String, f64, u32)>,
    votes: HashMap<u16, HashMap<String, f64>>,
}

fn lit_text(s: &Scalar) -> Option<String> {
    match s {
        Scalar::Tok(_) => None,
        Scalar::Ident(x) | Scalar::Quoted(x) | Scalar::Unquoted(x) | Scalar::Num(x) => Some(x.clone()),
        Scalar::I32(v) => Some(v.to_string()),
        Scalar::U32(v) => Some(v.to_string()),
        Scalar::U64(v) => Some(v.to_string()),
        Scalar::I64(v) => Some(v.to_string()),
        _ => None,
    }
}
// class: 0 int,1 float,2 bool,3 quoted,4 ident/unquoted,5 tok
fn bclass(s: &Scalar) -> u8 { match s { Scalar::I32(_) | Scalar::U32(_) | Scalar::U64(_) | Scalar::I64(_) => 0, Scalar::F64(_) | Scalar::D167(_) | Scalar::F32(_) => 1, Scalar::Bool(_) => 2, Scalar::Quoted(_) => 3, Scalar::Unquoted(_) | Scalar::Ident(_) => 4, Scalar::Tok(_) => 5, _ => 9 } }
fn tclass(s: &Scalar) -> u8 { match s { Scalar::Num(n) => if n.contains('.') { 1 } else { 0 }, Scalar::Quoted(_) => 3, Scalar::Ident(x) => if x == "yes" || x == "no" { 2 } else { 4 }, _ => 9 } }

impl Aligner {
    /// run `passes` rounds of alignment + voting; returns a tokens file ("0xID name" per line)
    pub fn infer(pairs: &[(Vec<Entry>, Vec<Entry>)], passes: usize) -> String {
        let mut al = Aligner::new();
        for pass in 0..passes {
            al.votes.clear();
            for (b, t) in pairs { al.align(b, t); }
            al.resolve(0.55);
            eprintln!("pass {} mapped {}", pass, al.map.len());
        }
        let mut v: Vec<_> = al.map.iter().collect(); v.sort();
        v.iter().map(|(k, n)| format!("0x{:04x} {}\n", k, n)).collect()
    }

    fn new() -> Self { Aligner { map: HashMap::new(), conf: HashMap::new(), votes: HashMap::new() } }

    fn scalar_sim(&self, b: &Scalar, t: &Scalar) -> f64 {
        let (bc, tc) = (bclass(b), tclass(t));
        let bt = match b { Scalar::Tok(id) => self.map.get(id).cloned(), Scalar::Bool(x) => Some(if *x { "yes".into() } else { "no".into() }), _ => lit_text(b) };
        let tt = lit_text(t);
        if bt.is_some() && bt == tt { return 3.0; }
        if bc == tc { return 1.0; }
        // int stored where text shows float etc
        if (bc == 0 || bc == 1) && (tc == 0 || tc == 1) { return 0.5; }
        if bc == 5 && (tc == 4 || tc == 2) { return 0.8; }
        if bc == 4 && tc == 3 || bc == 3 && tc == 4 { return 0.5; }
        0.0
    }
    fn val_sim(&self, b: &Value, t: &Value) -> Option<f64> {
        match (b, t) {
            (Value::Scalar(x), Value::Scalar(y)) => Some(self.scalar_sim(x, y)),
            (Value::Block(x), Value::Block(y)) => {
                let (a, c) = (x.len() as f64, y.len() as f64);
                let mut s = 1.0 + if a.max(c) == 0.0 { 1.0 } else { a.min(c) / a.max(c) };
                // first-key agreement
                if let (Some(e), Some(f)) = (x.first(), y.first()) { if self.key_eq(e, f) { s += 1.0; } }
                Some(s)
            }
            (Value::Rgb(_), _) | (_, Value::Rgb(_)) => Some(0.5),
            _ => None,
        }
    }
    fn key_eq(&self, b: &Entry, t: &Entry) -> bool {
        match (&b.key, &t.key) {
            (Some(Scalar::Tok(id)), Some(Scalar::Ident(n))) => self.map.get(id) == Some(n),
            (Some(k), Some(l)) => { let a = lit_text(k); a.is_some() && a == lit_text(l) }
            (None, None) => true,
            _ => false,
        }
    }

    /// returns (score, vote-weight); score <= 0 means not matchable
    fn key_score(&self, b: &Entry, t: &Entry) -> f64 {
        let vs = match self.val_sim(&b.val, &t.val) { Some(v) => v, None => return -1.0 };
        match (&b.key, &t.key) {
            (None, None) => 0.5 + vs * 0.5,
            (Some(Scalar::Tok(id)), Some(Scalar::Ident(tn))) => {
                if let Some((n, share, cnt)) = self.conf.get(id) {
                    if n == tn { return 6.0 + vs; }
                    if *share > 0.85 && *cnt >= 3 { return -1.0; }
                    return 0.3 + vs * 0.5;
                }
                // name already confidently owned by another token
                if self.name_owned(tn) { return 0.2 + vs * 0.3; }
                1.0 + vs
            }
            (Some(Scalar::Tok(_)), _) => -1.0,
            (Some(k), Some(l)) => { let a = lit_text(k); if a.is_some() && a == lit_text(l) { 6.0 + vs } else { -1.0 } }
            _ => -1.0,
        }
    }
    fn name_owned(&self, _n: &str) -> bool { false }

    fn vote(&mut self, id: u16, name: &str, w: f64) { *self.votes.entry(id).or_default().entry(name.to_string()).or_default() += w; }

    fn align(&mut self, b: &[Entry], t: &[Entry]) {
        if b.is_empty() || t.is_empty() { return; }
        let n = b.len(); let m = t.len();
        let pairs: Vec<(usize, usize)> = if (n as u64) * (m as u64) <= 20_000_000 { self.dp(b, t) } else { self.anchored(b, t) };
        for (i, j) in pairs {
            let (be, te) = (&b[i], &t[j]);
            let w = self.val_sim(&be.val, &te.val).unwrap_or(0.0) + 0.5;
            if let (Some(Scalar::Tok(id)), Some(Scalar::Ident(nm))) = (&be.key, &te.key) { self.vote(*id, nm, w); }
            match (&be.val, &te.val) {
                (Value::Block(x), Value::Block(y)) => self.align(x, y),
                (Value::Scalar(Scalar::Tok(id)), Value::Scalar(Scalar::Ident(nm))) => self.vote(*id, nm, 1.0),
                _ => {}
            }
        }
    }

    fn dp(&self, b: &[Entry], t: &[Entry]) -> Vec<(usize, usize)> {
        let n = b.len(); let m = t.len(); let w = m + 1;
        let mut s = vec![0f32; (n + 1) * (m + 1)];
        let mut sc = vec![0f32; n * m];
        for i in 0..n { for j in 0..m { sc[i * m + j] = self.key_score(&b[i], &t[j]) as f32; } }
        for i in 1..=n { for j in 1..=m {
            let mut best = s[(i - 1) * w + j].max(s[i * w + j - 1]);
            let ks = sc[(i - 1) * m + j - 1];
            if ks > 0.0 { best = best.max(s[(i - 1) * w + j - 1] + ks); }
            s[i * w + j] = best;
        }}
        let (mut i, mut j) = (n, m); let mut out = vec![];
        while i > 0 && j > 0 {
            let ks = sc[(i - 1) * m + j - 1];
            if ks > 0.0 && s[i * w + j] == s[(i - 1) * w + j - 1] + ks { out.push((i - 1, j - 1)); i -= 1; j -= 1; }
            else if s[i * w + j] == s[(i - 1) * w + j] { i -= 1 } else { j -= 1 }
        }
        out.reverse(); out
    }

    fn anchored(&self, b: &[Entry], t: &[Entry]) -> Vec<(usize, usize)> {
        let g = self.greedy(b, t);
        let mut anchors = vec![]; let mut lastj: isize = -1;
        for (i, j) in g { if j as isize > lastj { anchors.push((i, j)); lastj = j as isize; } }
        let mut out = vec![]; let (mut pi, mut pj) = (0usize, 0usize);
        anchors.push((b.len(), t.len()));
        for (ai, aj) in anchors {
            let (gb, gt) = (&b[pi..ai], &t[pj..aj]);
            if !gb.is_empty() && !gt.is_empty() && (gb.len() as u64) * (gt.len() as u64) <= 20_000_000 {
                for (x, y) in self.dp(gb, gt) { out.push((pi + x, pj + y)); }
            }
            if ai < b.len() { out.push((ai, aj)); }
            pi = ai + 1; pj = aj + 1;
        }
        out
    }

    fn greedy(&self, b: &[Entry], t: &[Entry]) -> Vec<(usize, usize)> {
        let mut idx: HashMap<String, Vec<usize>> = HashMap::new();
        for (j, e) in t.iter().enumerate() { if let Some(k) = &e.key { if let Some(s) = lit_text(k) { idx.entry(s).or_default().push(j); } } }
        for v in idx.values_mut() { v.reverse(); }
        let mut out = vec![];
        for (i, e) in b.iter().enumerate() {
            let key = match &e.key { Some(Scalar::Tok(id)) => self.map.get(id).cloned(), Some(k) => lit_text(k), None => None };
            if let Some(k) = key { if let Some(v) = idx.get_mut(&k) { if let Some(j) = v.pop() { out.push((i, j)); } } }
        }
        out
    }

    fn resolve(&mut self, min_share: f64) {
        let mut cands: Vec<(f64, u16, String, f64)> = vec![];
        for (id, vs) in &self.votes {
            let total: f64 = vs.values().sum();
            if let Some((nm, c)) = vs.iter().max_by(|a, b| a.1.partial_cmp(b.1).unwrap()) {
                let share = c / total;
                if share >= min_share { cands.push((*c, *id, nm.clone(), share)); }
            }
        }
        cands.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let mut used: std::collections::HashSet<String> = Default::default();
        self.map.clear(); self.conf.clear();
        for (c, id, nm, share) in cands { if used.insert(nm.clone()) { self.map.insert(id, nm.clone()); self.conf.insert(id, (nm, share, c as u32)); } }
    }
}
