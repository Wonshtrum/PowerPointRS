use std::fmt::Write;

use crate::filters::{CELL_MASK, CELL_SHIFT, CELL_SIZE};
use crate::runners::minimal::Presentation as Min;

pub type W = usize;
pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Upd {
    pub cell: u32,
    pub v_clr: W,
    pub v_set: W,
    pub t_clr: W,
    pub t_set: W,
}
impl Upd {
    fn is_empty(&self) -> bool {
        (self.v_clr | self.v_set | self.t_clr | self.t_set) == 0
    }
    fn then(&self, b: &Upd) -> Upd {
        let v_set = (self.v_set & !b.v_clr) | b.v_set;
        let t_set = (self.t_set & !b.t_clr) | b.t_set;
        Upd {
            cell: self.cell,
            v_set,
            t_set,
            v_clr: (self.v_clr | b.v_clr) & !v_set,
            t_clr: (self.t_clr | b.t_clr) & !t_set,
        }
    }
}

pub struct Ir {
    pub n: usize,
    pub m: usize,
    pub v: Vec<W>,
    pub t: Vec<W>,
    pub input: Vec<W>,
    pub output: Vec<W>,
    pub names: Vec<String>,
    // pub constraints: Vec<Expr>,
    /// click sections of each shape (empty = no context: falls to main / dead)
    pub secs: Vec<Vec<Upd>>,
}

trait ToBits {
    fn to_bits(self, n: usize) -> Vec<W>;
}
impl<T: std::iter::Iterator<Item = bool>> ToBits for T {
    fn to_bits(self, n: usize) -> Vec<W> {
        let mut v = vec![0; n]; //Vec::with_capacity(self.size_hint().1.unwrap_or_default());
        for (c, b) in self.map(|b| if b { 1 } else { 0 }).enumerate() {
            v[c >> CELL_SHIFT] |= b << (c & CELL_MASK);
        }
        v
    }
}

impl Ir {
    pub fn from_min(p: &Min) -> Ir {
        let mut v = p.states_dyn.cells.iter().map(|c| c.0).collect::<Vec<_>>();
        let mut t = p.states_dyn.cells.iter().map(|c| c.1).collect::<Vec<_>>();
        let n = p.states_const.len();
        let m = p.states_dyn.cells.len();
        let input = p.names.iter().map(|name| name.contains("INPUT")).to_bits(m);
        let output = p
            .names
            .iter()
            .map(|name| name.contains("OUTPUT"))
            .to_bits(m);
        //p.names.iter().map(|name| name.).chunks(CELL_SIZE).map(|names|)
        //let input = p.names.iter().enumerate().filter_map(|(i, name)| name.contains("INPUT").then_some(i as u32)).collect();
        //let output = p.names.iter().enumerate().filter_map(|(i, name)| name.contains("OUTPUT").then_some(i as u32)).collect();
        for sec in &p.timeline.main_context.animations {
            for a in sec {
                v[a.cell] &= !a.visibility.unset;
                v[a.cell] |= a.visibility.set;
                t[a.cell] &= !a.targeting.unset;
                t[a.cell] |= a.targeting.set;
            }
        }
        let mut secs = Vec::with_capacity(n);
        for s in 0..n {
            let ctx = &p.timeline.contexts[s];
            secs.push(ctx.animations.first().map_or_default(|sec| {
                let mut u: Vec<Upd> = sec
                    .iter()
                    .map(|a| Upd {
                        cell: a.cell as u32,
                        v_clr: a.visibility.unset,
                        v_set: a.visibility.set,
                        t_clr: a.targeting.unset,
                        t_set: a.targeting.set,
                    })
                    .filter(|u| !u.is_empty())
                    .collect();
                u.sort_by(|a, b| b.cell.cmp(&a.cell));
                u
            }));
        }
        Ir {
            n,
            m,
            v,
            t,
            names: p.names.clone(),
            input,
            output,
            secs,
        }
    }
    pub fn n_writes(&self) -> usize {
        self.secs
            .iter()
            .flatten()
            .map(|u| (u.v_clr | u.v_set | u.t_clr | u.t_set).count_ones() as usize)
            .sum()
    }
    pub fn n_multi(&self) -> usize {
        self.secs.iter().filter(|s| s.len() > 1).count()
    }
}

pub fn footer(names: &[String]) {
    let mut i = 0;
    let mut end = false;
    let names = names
        .iter()
        .map(|name| {
            name.replace("INPUT", "")
                .replace("OUTPUT", "")
                .replace("HIDE", "")
                .replace("+", "")
                .chars()
                .fold((String::new(), 0), |(mut s, mut l), c| {
                    if c == '(' {
                        l += 1;
                    }
                    if l == 0 {
                        s.push(c);
                    }
                    if c == ')' {
                        l -= 1;
                    }
                    (s, l)
                })
                .0
        })
        .collect::<Vec<_>>();
    while !end {
        end = true;
        print!("     ");
        for name in &names {
            if let Some(c) = name.chars().skip(i).next() {
                print!("{c}");
                end = false;
            } else {
                print!(" ");
            }
        }
        println!("");
        i += 1;
    }
}

#[inline(always)]
fn each_bit(cell: u32, mut m: W, mut f: impl FnMut(usize)) {
    while m != 0 {
        f(((cell as usize) << CELL_SHIFT) + m.trailing_zeros() as usize);
        m &= m - 1;
    }
}

#[derive(Clone, PartialEq, Eq)]
/// pTV
pub struct State {
    pub p00: Vec<W>,
    pub p01: Vec<W>,
    pub p10: Vec<W>,
    pub p11: Vec<W>,
}
impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (n, p) in [
            ("p00", &self.p00),
            ("p01", &self.p01),
            ("p10", &self.p10),
            ("p11", &self.p11),
        ] {
            f.write_str(n)?;
            f.write_str(": ")?;
            for c in 0..p.len() {
                for b in 0..CELL_SIZE {
                    if p[c] & (1 << b) == 0 {
                        f.write_char('_')?;
                    } else {
                        f.write_char('1')?;
                    }
                }
            }
            f.write_char('\n')?;
        }
        Ok(())
    }
}

impl State {
    fn new(n: usize) -> Self {
        Self {
            p00: vec![0; n],
            p01: vec![0; n],
            p10: vec![0; n],
            p11: vec![0; n],
        }
    }
    fn join(&mut self, o: &State) -> bool {
        let mut ch = false;
        for c in 0..self.p00.len() {
            for (a, b) in [
                (&mut self.p00[c], o.p00[c]),
                (&mut self.p01[c], o.p01[c]),
                (&mut self.p10[c], o.p10[c]),
                (&mut self.p11[c], o.p11[c]),
            ] {
                let n = *a | b;
                if n != *a {
                    ch = true;
                    *a = n;
                }
            }
        }
        ch
    }
    fn apply(&mut self, ups: &[Upd]) {
        for u in ups {
            let c = u.cell as usize;
            let (a00, a01, a10, a11) = (self.p00[c], self.p01[c], self.p10[c], self.p11[c]);
            // T update (per V plane)
            let keep = !(u.t_clr | u.t_set);
            let s0 = a00 | a10;
            let s1 = a01 | a11;
            let b00 = (a00 & keep) | (s0 & u.t_clr);
            let b10 = (a10 & keep) | (s0 & u.t_set);
            let b01 = (a01 & keep) | (s1 & u.t_clr);
            let b11 = (a11 & keep) | (s1 & u.t_set);
            // V update (per T plane)
            let keep = !(u.v_clr | u.v_set);
            let s0 = b00 | b01;
            let s1 = b10 | b11;
            self.p00[c] = (b00 & keep) | (s0 & u.v_clr);
            self.p01[c] = (b01 & keep) | (s0 & u.v_set);
            self.p10[c] = (b10 & keep) | (s1 & u.v_clr);
            self.p11[c] = (b11 & keep) | (s1 & u.v_set);
        }
    }
    /// shapes that may be selected (possible W)
    #[inline]
    fn pw(&self, c: usize) -> W {
        self.p11[c]
    }
    /// shapes that are surely W (definitely W)
    #[inline]
    fn dw(&self, c: usize) -> W {
        self.p11[c] & !(self.p00[c] | self.p01[c] | self.p10[c])
    }
    /// V surely 0
    #[inline]
    fn kz_v(&self, c: usize) -> W {
        !(self.p10[c] | self.p11[c])
    }
    /// V surely 1
    #[inline]
    fn ko_v(&self, c: usize) -> W {
        !(self.p00[c] | self.p01[c])
    }
    /// T surely 0
    #[inline]
    fn kz_t(&self, c: usize) -> W {
        !(self.p01[c] | self.p11[c])
    }
    /// T surely 1
    #[inline]
    fn ko_t(&self, c: usize) -> W {
        !(self.p00[c] | self.p10[c])
    }
    /// descending list of shapes that may be selected, up to the first sure one
    fn candidates(&self) -> Vec<(usize, bool)> {
        let mut out = vec![];
        for c in (0..self.p00.len()).rev() {
            let (mut m, d) = (self.pw(c), self.dw(c));
            while m != 0 {
                let b = CELL_SIZE - 1 - m.leading_zeros() as usize;
                let def = d >> b & 1 != 0;
                out.push(((c << CELL_SHIFT) + b, def));
                if def {
                    return out;
                }
                m &= !((1 as W) << b);
            }
        }
        out
    }
    /// child state when candidate i is the selected shape (all higher candidates are not W)
    fn refine(&self, cands: &[(usize, bool)], i: usize) -> State {
        let mut s = self.clone();
        for &(j, _) in &cands[..i] {
            let (c, b) = (j >> CELL_SHIFT, (1 as W) << (j & CELL_MASK));
            s.p11[c] &= !b;
        }
        let (j, def) = cands[i];
        if !def {
            let (c, b) = (j >> CELL_SHIFT, (1 as W) << (j & CELL_MASK));
            s.p00[c] &= !b;
            s.p01[c] &= !b;
            s.p10[c] &= !b;
            s.p11[c] |= b;
        }
        s
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Diff {
    pub t0: Vec<W>,
    pub t1: Vec<W>,
    pub v0: Vec<W>,
    pub v1: Vec<W>,
}
impl std::fmt::Debug for Diff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (n, p) in [
            (" t0", &self.t0),
            (" t1", &self.t1),
            (" v0", &self.v0),
            (" v1", &self.v1),
        ] {
            f.write_str(n)?;
            f.write_str(": ")?;
            for c in 0..p.len() {
                for b in 0..CELL_SIZE {
                    if p[c] & (1 << b) == 0 {
                        f.write_char('_')?;
                    } else {
                        f.write_char('1')?;
                    }
                }
            }
            f.write_char('\n')?;
        }
        Ok(())
    }
}

impl Diff {
    fn new(n: usize, v: bool) -> Self {
        let v = if v { !0 } else { 0 };
        Self {
            t0: vec![v; n],
            t1: vec![v; n],
            v0: vec![v; n],
            v1: vec![v; n],
        }
    }
    fn set(&mut self, v: bool) {
        let v = if v { !0 } else { 0 };
        for i in 0..self.t0.len() {
            self.t0[i] |= v;
            self.t1[i] |= v;
            self.v0[i] |= v;
            self.v1[i] |= v;
        }
    }
    fn union(&mut self, other: &Self) {
        for i in 0..self.t0.len() {
            self.t0[i] |= other.t0[i];
            self.t1[i] |= other.t1[i];
            self.v0[i] |= other.v0[i];
            self.v1[i] |= other.v1[i];
        }
    }
    fn intersect(&mut self, other: &Self) {
        for i in 0..self.t0.len() {
            self.t0[i] &= other.t0[i];
            self.t1[i] &= other.t1[i];
            self.v0[i] &= other.v0[i];
            self.v1[i] &= other.v1[i];
        }
    }
}

pub fn process(ir: Ir) -> State {
    let mut s = State::new(ir.m);
    for c in 0..ir.m {
        let (t, v, i) = (ir.t[c], ir.v[c], ir.input[c]);
        s.p00[c] = !t & (!v | i);
        s.p01[c] = !t & (v | i);
        s.p10[c] = t & (!v | i);
        s.p11[c] = t & (v | i);
    }
    println!("{s:?}");
    let mut union_set = Diff::new(ir.m, false);
    //let mut ctx = Vec::new();
    for _ in 0..4 {
        let cands = s.candidates();
        for (c, d) in &cands {
            println!("| {c} {d} {:?}", ir.names[*c]);
        }
        if let [(c, d), ..] = cands.as_slice() {
            s = s.refine(&[(*c, *d)], 0);
            s.apply(&ir.secs[*c]);
        }
        println!("{s:?}");
    }
    s
}
