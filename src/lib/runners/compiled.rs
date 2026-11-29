use std::collections::BTreeMap;
use std::fmt::Write;

use crate::filters::{CELL_MASK, CELL_SHIFT, CELL_SIZE};
use crate::runners::minimal::{Presentation as Min, ShapeConstState};
use crate::Color;

pub type W = usize;
pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Upd {
    pub cell: u32,
    pub v_clr: W,
    pub v_set: W,
    pub t_clr: W,
    pub t_set: W,
}

impl std::fmt::Debug for Upd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Upd")
            .field("cell", &self.cell)
            .field("v_clr", &BinCellDebug::raw(self.v_clr))
            .field("v_set", &BinCellDebug::raw(self.v_set))
            .field("t_clr", &BinCellDebug::raw(self.t_clr))
            .field("t_set", &BinCellDebug::raw(self.t_set))
            .finish()
    }
}

struct BinCellDebug<'a> {
    cell: W,
    dwarf: Option<&'a [ShapeConstState]>,
}
impl<'a> BinCellDebug<'a> {
    fn raw(cell: W) -> Self {
        Self { cell, dwarf: None }
    }
}
impl<'a> std::fmt::Debug for BinCellDebug<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for i in 0..CELL_SIZE {
            if self.cell >> i & 1 == 0 {
                f.write_char('_')?;
            } else if let Some(c) = self.dwarf.and_then(|d| d.get(i)) {
                let Color { r, g, b } = c.color;
                f.write_fmt(format_args!("\x1b[48;2;{r};{g};{b}m1\x1b[m"))?;
            } else {
                f.write_char('#')?;
            }
        }
        f.write_char('|')?;
        Ok(())
    }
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
    /// nb bits
    pub n: usize,
    /// nb cells
    pub m: usize,
    pub v: Vec<W>,
    pub t: Vec<W>,
    pub secs: Vec<Vec<Upd>>,

    pub input: Vec<W>,
    pub output: Vec<W>,
    pub names: Vec<String>,
    /// click sections of each shape (empty = no context: falls to main / dead)
    pub dwarf: Vec<ShapeConstState>,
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
            secs,
            input,
            output,
            names: p.names.clone(),
            dwarf: p.states_const.clone(),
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
        for (j, name) in names.iter().enumerate() {
            if let Some(c) = name.chars().skip(i).next() {
                print!("{c}");
                end = false;
            } else {
                print!(" ");
            }
            if (j + 1) % CELL_SIZE == 0 {
                print!("|");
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
#[inline(always)]
fn shape_bit(shape: usize) -> (u32, W) {
    ((shape >> CELL_SHIFT) as u32, 1 << (shape & CELL_MASK))
}

#[derive(Clone, PartialEq, Eq)]
/// pTV
pub struct State {
    pub p00: Vec<W>,
    pub p01: Vec<W>,
    pub p10: Vec<W>,
    pub p11: Vec<W>,
}
impl State {
    fn debug<'a>(&'a self, dwarf: &'a [ShapeConstState]) -> DebugState<'a> {
        DebugState { state: self, dwarf }
    }
}

struct DebugState<'a> {
    state: &'a State,
    dwarf: &'a [ShapeConstState],
}
impl<'a> std::fmt::Debug for DebugState<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let len = self.dwarf.len();
        for (n, p, nl) in [
            ("p00", &self.state.p00, true),
            ("p01", &self.state.p01, true),
            ("p10", &self.state.p10, true),
            ("p11", &self.state.p11, false),
        ] {
            f.write_str(n)?;
            f.write_str(": ")?;
            for (i, cell) in p.iter().copied().enumerate() {
                let a = i << CELL_SHIFT;
                let b = std::cmp::min(len, (i + 1) << CELL_SHIFT);
                BinCellDebug {
                    cell,
                    dwarf: self.dwarf.get(a..b),
                }
                .fmt(f)?;
            }
            if nl {
                f.write_char('\n')?;
            }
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
    fn from_ir(ir: &Ir) -> Self {
        let mut s = Self::new(ir.m);
        for c in 0..ir.m {
            let (t, v, i) = (ir.t[c], ir.v[c], ir.input[c]);
            s.p00[c] = !t & (!v | i);
            s.p01[c] = !t & (v | i);
            s.p10[c] = t & (!v | i);
            s.p11[c] = t & (v | i);
        }
        s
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
            let a00 = self.p00[c];
            let a01 = self.p01[c];
            let a10 = self.p10[c];
            let a11 = self.p11[c];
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
    #[inline]
    fn superposed(&self, c: usize) -> W {
        let p00 = self.p00[c];
        let p01 = self.p01[c];
        let p10 = self.p10[c];
        let p11 = self.p11[c];
        ((p00 & p01) | (p00 & p10) | (p00 & p11)) | ((p01 & p10) | (p01 & p11)) | (p10 & p11)
    }
    #[inline]
    fn any(&self, c: usize) -> W {
        self.p00[c] | self.p01[c] | self.p10[c] | self.p11[c]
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
    fn first_candidate(&self) -> Option<(usize, bool)> {
        for c in (0..self.p00.len()).rev() {
            let (m, d) = (self.pw(c), self.dw(c));
            if m != 0 {
                let b = CELL_SIZE - 1 - m.leading_zeros() as usize;
                let def = d >> b & 1 != 0;
                return Some(((c << CELL_SHIFT) + b, def));
            }
        }
        None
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

#[derive(Debug, Clone)]
struct Pending {
    shape: usize,
    then_writes: Vec<Upd>,
    else_writes: Vec<Upd>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.then_writes.iter().all(Upd::is_empty) && self.else_writes.iter().all(Upd::is_empty)
    }
    fn prune_dead_writes(&mut self, overwrites: &[Upd]) {
        self.then_writes.iter_mut().for_each(|u| {
            for over in overwrites {
                if u.cell == over.cell {
                    let t_mask = over.t_clr | over.t_set;
                    let v_mask = over.v_clr | over.v_set;
                    u.t_clr &= !t_mask;
                    u.t_set &= !t_mask;
                    u.v_clr &= !v_mask;
                    u.v_set &= !v_mask;
                }
            }
        });
        self.then_writes.retain(|u| !u.is_empty())
    }
}

#[derive(Clone)]
struct LazyState {
    base: State,
    pending: Vec<Pending>,
}

impl LazyState {
    fn from_ir(ir: &Ir) -> Self {
        Self {
            base: State::from_ir(ir),
            pending: Vec::new(),
        }
    }

    fn view(&self) -> State {
        let mut state = self.base.clone();
        // INVARIANT: pending writes commute
        for p in &self.pending {
            for u in &p.then_writes {
                let c = u.cell as usize;
                let a00 = self.base.p00[c];
                let a01 = self.base.p01[c];
                let a10 = self.base.p10[c];
                let a11 = self.base.p11[c];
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
                let c00 = (b00 & keep) | (s0 & u.v_clr);
                let c01 = (b01 & keep) | (s0 & u.v_set);
                let c10 = (b10 & keep) | (s1 & u.v_clr);
                let c11 = (b11 & keep) | (s1 & u.v_set);

                // join base configuration with then-pending configuration
                state.p00[c] |= c00;
                state.p01[c] |= c01;
                state.p10[c] |= c10;
                state.p11[c] |= c11;
            }
            for u in &p.else_writes {
                let c = u.cell as usize;
                let a00 = self.base.p00[c];
                let a01 = self.base.p01[c];
                let a10 = self.base.p10[c];
                let a11 = self.base.p11[c];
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
                let c00 = (b00 & keep) | (s0 & u.v_clr);
                let c01 = (b01 & keep) | (s0 & u.v_set);
                let c10 = (b10 & keep) | (s1 & u.v_clr);
                let c11 = (b11 & keep) | (s1 & u.v_set);

                // join base configuration with pending configuration
                state.p00[c] |= c00;
                state.p01[c] |= c01;
                state.p10[c] |= c10;
                state.p11[c] |= c11;
            }
        }
        state
    }

    fn writers_on(&self, shape: usize) -> Vec<usize> {
        let (cell, bit) = shape_bit(shape);
        self.pending
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let on_then = p
                    .then_writes
                    .iter()
                    .any(|u| u.cell == cell && (u.t_clr | u.t_set | u.v_clr | u.v_set) & bit != 0);
                let on_else = p
                    .else_writes
                    .iter()
                    .any(|u| u.cell == cell && (u.t_clr | u.t_set | u.v_clr | u.v_set) & bit != 0);
                (on_then || on_else).then_some(i)
            })
            .collect::<Vec<_>>()
    }

    fn defer_prepare(&self, shape: usize, writes: &mut Vec<Upd>) {
        let (cell, bit) = shape_bit(shape);
        // INVARIANT: pending shape state is completely known when resolved
        if let Some(u) = writes.iter_mut().find(|u| u.cell == cell) {
            if (u.t_clr & bit) == 0 {
                u.t_set |= bit;
            }
            if (u.v_clr & bit) == 0 {
                u.v_set |= bit;
            }
            // INVARIANT: a shape can only be deferred if it deactivates itself
            assert_eq!((u.t_clr | u.v_clr) & bit, bit)
        } else {
            // INVARIANT: a deferred shape overwrites itself
            unreachable!();
        }
        // agreeing writes on known bits are dead
        writes.iter_mut().for_each(|u| {
            let c = u.cell as usize;
            let p00 = self.base.p00[c];
            let p01 = self.base.p01[c];
            let p10 = self.base.p10[c];
            let p11 = self.base.p11[c];
            let t0 = p00 | p01;
            let t1 = p10 | p11;
            let v0 = p00 | p10;
            let v1 = p01 | p11;
            u.t_clr &= !(t0 & !t1);
            u.t_set &= !(t1 & !t0);
            u.v_clr &= !(v0 & !v1);
            u.v_set &= !(v1 & !v0);
        });
        writes.retain(|u| !u.is_empty());
        // INVARIANT: defer shape disagrees on at least its bits, so writes is not empty
        assert!(!writes.is_empty());
    }

    fn defer_else(&mut self, shape: usize, mut writes: Vec<Upd>, chain: usize) {
        self.defer_prepare(shape, &mut writes);
        let (cell, bit) = shape_bit(shape);
        let p = self
            .pending
            .iter_mut()
            .find(|p| p.shape == chain)
            .expect("chain on existing shape");
        // INVARIANT: pending shape state is completely known when resolved
        if let Some(u) = p.then_writes.iter_mut().find(|u| u.cell == cell) {
            if (u.t_clr & bit) == 0 {
                u.t_set |= bit;
            }
            if (u.v_clr & bit) == 0 {
                u.v_set |= bit;
            }
            // INVARIANT: a shape can only be else-chained if "then" deactivates it
            assert_eq!((u.t_clr | u.v_clr) & bit, bit)
        } else {
            // INVARIANT: a shape can only be else-chained if "then" overwrites it
            unreachable!();
        }
        merge(&mut p.else_writes, &writes);
        // TODO: not sure about this, can a merge resolve a pending state?
        self.assert_no_dead_writers();
        // INVARIANT: a defer_else shape is definitely p11
        // masking it, the shape has no configuration left in base
        // since both branch overwrites it completely, default it to p00
        // TODO: is this safe?
        self.base.p11[cell as usize] &= !bit;
        assert_eq!(self.base.any(cell as usize), !bit);
        self.base.p00[cell as usize] |= bit;
    }

    fn defer(&mut self, shape: usize, mut writes: Vec<Upd>, chain: Option<usize>) {
        self.defer_prepare(shape, &mut writes);
        let (cell, bit) = shape_bit(shape);
        if let Some(chain) = chain {
            let p = self
                .pending
                .iter_mut()
                .find(|p| p.shape == chain)
                .expect("chain on existing shape");
            merge(&mut p.then_writes, &writes);
            // TODO: not sure about this, can a merge resolve a pending state?
            self.assert_no_dead_writers();
        } else {
            self.pending.push(Pending {
                shape,
                then_writes: writes,
                else_writes: Vec::new(),
            });
        }
        self.base.p11[cell as usize] &= !bit;
        // INVARIANT: a shape can only be deferred if p11 is set as well as at least one other configuration
        // TODO: prove it is true for chains
        assert_eq!(self.base.any(cell as usize), !0);
    }

    fn prune_dead_writes(&mut self, overwrites: &[Upd]) {
        self.pending
            .iter_mut()
            .for_each(|p| p.prune_dead_writes(overwrites));
        self.prune_dead_writers();
    }
    fn prune_dead_writers(&mut self) {
        self.pending.retain(|p| !p.is_empty())
    }
    fn assert_no_dead_writers(&mut self) {
        assert!(!self.pending.iter().any(|p| p.is_empty()))
    }

    fn decide_zero(&self, index: usize) -> LazyState {
        let mut s = self.clone();
        let writer = s.pending.remove(index);
        // INVARIANT: TODO prove pending writes have the same effect now as when the shape was deferred
        s.base.apply(&writer.else_writes);
        s.prune_dead_writes(&writer.else_writes);
        s
    }

    fn decide_one(&self, index: usize) -> LazyState {
        let mut s = self.clone();
        let writer = s.pending.remove(index);
        // INVARIANT: TODO prove pending writes have the same effect now as when the shape was deferred
        s.base.apply(&writer.then_writes);
        s.prune_dead_writes(&writer.then_writes);
        s
    }
}

fn merge(writes: &mut Vec<Upd>, others: &[Upd]) {
    writes.iter_mut().for_each(|u| {
        others.iter().for_each(|o| {
            if u.cell == o.cell {
                *u = u.then(o)
            }
        })
    });
    for o in others {
        if !writes.iter().any(|u| u.cell == o.cell) {
            writes.push(*o);
        }
    }
    writes.retain(|u| !u.is_empty());
}

//
// {a,b,c} LUT
//  -> [0,0,0] => ...
//  -> [0,0,1] => ...
//  -> [0,1,0] => ...
//  -> [0,1,1] => ...
//  -> [1,0,0] => ...
//  -> [1,0,1] => ...
//  -> [1,1,0] => ...
//  -> [1,1,1] => ...
//
// {a,b,c} ONE-HOT
//  -> [0,0,0] => ...
//  -> [0,0,1] => ...
//  -> [0,1,0] => ...
//  -> [1,0,0] => ...
//
// {a,b,c} INDEPENDANT
//  -> [0,b,c] => ...
//    -> [0,0,c] => ...
//      -> [0,0,0] => ...
//      -> [0,0,1] => ...
//    -> [0,1,c] => ...
//      -> [0,1,0] => ...
//      -> [0,1,1] => ...
//  -> [1,b,c] => ...
//    -> [1,0,c] => ...
//      -> [1,0,0] => ...
//      -> [1,0,1] => ...
//    -> [1,1,c] => ...
//      -> [1,1,0] => ...
//      -> [1,1,1] => ...
//

enum Branch {
    Single {
        shape: u32,
        on_0: (Vec<Upd>, usize),
        on_1: (Vec<Upd>, usize),
    },
    Many {
        shapes: Vec<u32>,
        table: BTreeMap<u64, (Vec<Upd>, usize)>,
    },
}

struct Node {
    state: State,
    branch: Branch,
}

pub fn process(ir: &Ir, limit: usize) -> Vec<()> {
    let dwarf = &ir.dwarf;
    println!("{}", dwarf.len());
    let mut cfg = Vec::new();
    let mut work = vec![LazyState::from_ir(ir)];
    while let Some(mut s) = work.pop() {
        println!("remaining work: {}", work.len());
        let view = s.view();
        println!(
            "pending: {:?}",
            s.pending
                .iter()
                .map(|p| (p.shape, p.then_writes.len(), p.else_writes.len()))
                .collect::<Vec<_>>()
        );
        println!("{:?}", view.debug(dwarf));
        let Some((shape, def)) = view.first_candidate() else {
            println!("halt!");
            break;
        };
        {
            print!("m11: ");
            let mut i = 0;
            let candidates = view.candidates();
            for (c, d) in candidates.iter().rev() {
                let c = c + 1 + c / CELL_SIZE;
                print!("{:>pad$}", if *d { '^' } else { '?' }, pad = c - i);
                i = c;
            }
            println!("");
        }
        println!("candidates: {:?}", view.candidates());
        println!("first hit: {shape}");
        let writers = s.writers_on(shape);
        let writers_record = writers
            .iter()
            .map(|i| s.pending[*i].shape)
            .collect::<Vec<_>>();
        println!("writers: {writers_record:?}");

        let writes = ir.secs[shape].as_slice();
        let (cell, bit) = shape_bit(shape);
        let can_be_deferred = writes
            .iter()
            .any(|u| u.cell == cell && (u.t_clr | u.v_clr) & bit != 0);
        if can_be_deferred && writers.len() == 1 {
            // INVARIANT: shape is dirty
            assert!(!def);

            // INVARIANT: TODO prove this is sound
            // a candidate that can be set pending and depends on a single pending shape does not need to split
            // we can merge it as a pending chain
            // TODO: shape in Pending reference the first in the chain and may need a generation
            // INVARIANT: dw_z and dw_o can be computed on base, view is unecessary since only one
            // writer affects this shape
            let p = &s.pending[writers[0]];
            let mut s1 = s.base.clone();
            s1.apply(&p.then_writes);
            let dw_z = s.base.dw(cell as usize) & bit != 0;
            let dw_o = s1.dw(cell as usize) & bit != 0;
            let chain = p.shape;
            println!("chain {shape} on {chain}: {dw_z}/{dw_o}");
            if dw_o && !dw_z {
                // if the shape is p11 only when writer is set, we can merge the 2 effects
                s.defer(shape, writes.to_vec(), Some(chain));
                work.push(s);
                continue;
            }
            if dw_z && !dw_o {
                // if the shape is p11 only writer is unset, we merge it in the "else" branch
                s.defer_else(shape, writes.to_vec(), chain);
                work.push(s);
                continue;
            }
            if dw_o && dw_z {
                // INVARIANT: if shape depends on writer it can't be definitely p11 in both branches
                unreachable!();
            }
            // shape does not only depend on the writer, fallback to table builder
            // TODO: prove it depends directly on inputs (maybe represent inputs as writers so
            // invariants are simpler)
        }
        if !writers.is_empty() {
            // INVARIANT: shape is dirty
            assert!(!def);

            let candidates_record = view.candidates();

            let mut writer = writers[0];
            let mut work: Vec<(LazyState, Vec<bool>, usize)> = Vec::new();
            let mut decisions = Vec::new();
            let mut rank = 0;
            let mut table = BTreeMap::new();
            'next: loop {
                println!(
                    "decisions: {decisions:?}, writer: {}",
                    s.pending[writer].shape
                );
                let s0 = s.decide_zero(writer);
                println!("if zero:\n{:?}", s0.view().debug(dwarf));
                let mut d0 = decisions.clone();
                d0.push(false);
                work.push((s0, d0, rank + 1));
                let s1 = s.decide_one(writer);
                println!("if one:\n{:?}", s1.view().debug(dwarf));
                let mut d1 = decisions.clone();
                d1.push(true);
                work.push((s1, d1, rank + 1));
                while let Some((next, next_d, next_r)) = work.pop() {
                    let Some((next_shape, next_def)) = next.view().first_candidate() else {
                        panic!("can that happen???");
                    };
                    if !candidates_record.iter().any(|c| c.0 == next_shape) {
                        panic!("can that happen???");
                    }
                    let next_writers = next.writers_on(next_shape);
                    println!(
                        "next_shape: {next_shape}, next_def: {next_def}, next_writers: {:?}",
                        next_writers
                            .iter()
                            .map(|i| next.pending[*i].shape)
                            .collect::<Vec<_>>()
                    );
                    if next_writers.is_empty() {
                        // next is not necessarily def, it can directly depend on input
                        // assert!(next_def);
                        // branch is finished! record LUT entry
                        println!("LEAF {next_d:?}");
                        table.insert(next_d, next_shape);
                        continue;
                    }
                    rank = next_r;
                    decisions = next_d;
                    writer = next_writers[0];
                    println!(
                        "recorded: {:?}, rank: {}, next_writer: {}",
                        writers_record, rank, next.pending[writer].shape
                    );
                    if !writers_record[rank..].contains(&next.pending[writer].shape) {
                        panic!("can that happen???");
                    }
                    // split on next writer
                    s = next;
                    continue 'next;
                }
                println!("{table:#?}");
                break;
            }
            // for this candidate
            // test all writers combination (eager ordered prunning)
            // -> builds full LUT
            // when fully resolved, test if candidate list changed
            // if true split
            // else merge?
        } else if def {
            println!("commit {shape}");
            // INVARIANT: TODO prove later constant writes commute with live pending writes
            s.base.apply(writes);
            s.prune_dead_writes(writes);
            work.push(s);
        } else if can_be_deferred {
            println!("defer {shape}");
            let writes = writes.to_vec();
            s.defer(shape, writes, None);
            work.push(s);
        } else {
            // can't be deferred, split immediately
            todo!("split")
        }
    }
    cfg
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBES: usize = 3;
    const ENTRIES: usize = 1 << PROBES;

    // single cell: shape index = bit index, higher index wins.
    // entry j is shape ENTRIES-1-j (entry 0 wins over entry 1 ...), probes sit above them.
    fn entry_shape(j: usize) -> usize {
        ENTRIES - 1 - j
    }
    fn probe_shape(k: usize) -> usize {
        ENTRIES + k
    }
    fn bit(shape: usize) -> W {
        (1 as W) << shape
    }

    /// Probe k (V unknown) disarms itself and every entry whose index has a 0 at bit k.
    /// Entries are armed and disarm themselves.
    fn decoder() -> Ir {
        let n = ENTRIES + PROBES;
        let (mut t, mut v, mut input) = (0, 0, 0);
        let mut secs = vec![Vec::new(); n];
        let mut names = vec![String::new(); n];
        for k in 0..PROBES {
            let mut clear = bit(probe_shape(k));
            for j in 0..ENTRIES {
                if j >> k & 1 == 0 {
                    clear |= bit(entry_shape(j));
                }
            }
            secs[probe_shape(k)] = vec![Upd {
                t_clr: clear,
                ..Default::default()
            }];
            names[probe_shape(k)] = format!("P{k}");
            t |= bit(probe_shape(k));
            input |= bit(probe_shape(k));
        }
        for j in 0..ENTRIES {
            secs[entry_shape(j)] = vec![Upd {
                t_clr: bit(entry_shape(j)),
                ..Default::default()
            }];
            names[entry_shape(j)] = format!("E{j}");
            t |= bit(entry_shape(j));
            v |= bit(entry_shape(j));
        }
        Ir {
            n,
            m: 1,
            v: vec![v],
            t: vec![t],
            secs,
            input: vec![input],
            output: vec![0],
            names,
            dwarf: Vec::new(),
        }
    }

    #[test]
    fn pending_agreeing_writes_are_pruned() {
        let ir = Ir {
            n: 2,
            m: 1,
            v: vec![0b11],
            t: vec![0b11],
            secs: vec![
                vec![
                    // masks itself
                    Upd {
                        cell: 0,
                        v_clr: 1,
                        v_set: 0,
                        t_clr: 0,
                        t_set: 0,
                    },
                ],
                vec![
                    // masks itself and set visible known to be visible shape
                    Upd {
                        cell: 0,
                        v_clr: 2,
                        v_set: 1,
                        t_clr: 0,
                        t_set: 0,
                    },
                ],
            ],
            input: vec![2],
            output: vec![1],
            names: Vec::new(),
            dwarf: Vec::new(),
        };
        process(&ir, 10_000);
    }

    #[test]
    fn decoder_table_is_one_leaf_per_address() {
        let ir = decoder();
        let leaves = process(&ir, 10_000);
        // assert_eq!(leaves.len(), ENTRIES);
        // let mut seen = vec![false; ENTRIES];
        // for leaf in &leaves {
        //     let address = leaf
        //         .decisions
        //         .iter()
        //         .filter(|d| d.fired)
        //         .map(|d| 1 << (d.shape - ENTRIES))
        //         .sum::<usize>();
        //     assert_eq!(leaf.winner, Some(entry_shape(address)));
        //     assert!(leaf.state.pending.is_empty());
        //     assert!(!seen[address]);
        //     seen[address] = true;
        // }
    }

    #[test]
    fn known_state_is_a_single_leaf_without_decisions() {
        let mut ir = decoder();
        ir.input = vec![0];
        let leaves = process(&ir, 10_000);
        // probes are T=1 V=0: never selected; E0 wins and disarms itself
        // assert_eq!(leaves.len(), 1);
        // assert!(leaves[0].decisions.is_empty());
        // assert_eq!(leaves[0].winner, Some(entry_shape(0)));
    }
}
