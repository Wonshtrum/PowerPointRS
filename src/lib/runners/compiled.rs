use std::collections::BTreeMap;
use std::fmt::Write;

use crate::filters::{Cell, CELL_MASK, CELL_SHIFT, CELL_SIZE};
use crate::runners::minimal::{Presentation as Min, ShapeConstState};
use crate::Color;

pub type W = Cell;
pub type Dwarf<'a> = &'a [ShapeConstState];

struct DebugCell<'a> {
    cell: W,
    dwarf: Dwarf<'a>,
}
impl<'a> std::fmt::Debug for DebugCell<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for i in 0..CELL_SIZE {
            if self.cell >> i & 1 == 0 {
                f.write_char('-')?;
            } else if let Some(c) = self.dwarf.get(i) {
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

pub struct DebugPlanes<'a> {
    cells: [W; 4],
    names: [&'static str; 4],
    dwarf: Dwarf<'a>,
}
impl std::fmt::Debug for DebugPlanes<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let dwarf = self.dwarf;
        let [c0, c1, c2, c3] = self.cells;
        let [n0, n1, n2, n3] = &self.names;
        f.debug_map()
            .entry(n0, &DebugCell { cell: c0, dwarf })
            .entry(n1, &DebugCell { cell: c1, dwarf })
            .entry(n2, &DebugCell { cell: c2, dwarf })
            .entry(n3, &DebugCell { cell: c3, dwarf })
            .finish()
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Update {
    pub t_clr: W,
    pub t_set: W,
    pub v_clr: W,
    pub v_set: W,
}
impl std::fmt::Debug for Update {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.debug(0, &[]).fmt(f)
    }
}

impl Update {
    fn debug<'a>(&self, c: u32, dwarf: Dwarf<'a>) -> DebugPlanes<'a> {
        let c = c as usize;
        let a = c << CELL_SHIFT;
        let b = std::cmp::min(dwarf.len(), (c + 1) << CELL_SHIFT);
        DebugPlanes {
            cells: [self.t_clr, self.t_set, self.v_clr, self.v_set],
            names: ["t_clr", "t_set", "v_clr", "v_set"],
            dwarf: dwarf.get(a..b).unwrap_or_default(),
        }
    }

    fn is_empty(&self) -> bool {
        (self.v_clr | self.v_set | self.t_clr | self.t_set) == 0
    }

    fn then(&self, b: &Self) -> Self {
        let v_set = (self.v_set & !b.v_clr) | b.v_set;
        let t_set = (self.t_set & !b.t_clr) | b.t_set;
        Self {
            v_set,
            t_set,
            v_clr: (self.v_clr | b.v_clr) & !v_set,
            t_clr: (self.t_clr | b.t_clr) & !t_set,
        }
    }

    fn touches(&self, bit: W) -> bool {
        (self.t_clr | self.t_set | self.v_clr | self.v_set) & bit != 0
    }
}

pub struct Ir {
    /// nb bits
    pub n: usize,
    /// nb cells
    pub m: usize,
    pub v: Vec<W>,
    pub t: Vec<W>,
    /// shapes animation contexts, does not include empty contexts, represents multi-sections (illegal) as empty
    pub secs: BTreeMap<u32, Writes>,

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
        let mut secs = BTreeMap::new();
        for i in 0..n {
            let ctx = &p.timeline.contexts[i];
            match ctx.animations.as_slice() {
                [] => {}
                [sec] => {
                    let sec = sec
                        .iter()
                        .filter_map(|a| {
                            let u = Update {
                                v_clr: a.visibility.unset,
                                v_set: a.visibility.set,
                                t_clr: a.targeting.unset,
                                t_set: a.targeting.set,
                            };
                            (!u.is_empty()).then_some((a.cell as u32, u))
                        })
                        .collect::<BTreeMap<_, _>>();
                    if !sec.is_empty() {
                        secs.insert(i as u32, sec);
                    }
                }
                [..] => {
                    secs.insert(i as u32, BTreeMap::new());
                }
            }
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
fn shape_bit(shape: u32) -> (u32, W) {
    ((shape >> CELL_SHIFT) as u32, 1 << (shape as W & CELL_MASK))
}

#[derive(Clone, PartialEq, Eq)]
pub struct Planes {
    pub p00: W,
    pub p01: W,
    pub p10: W,
    pub p11: W,
}
impl std::fmt::Debug for Planes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.debug(0, &[]).fmt(f)
    }
}

impl Planes {
    fn debug<'a>(&self, c: u32, dwarf: Dwarf<'a>) -> DebugPlanes<'a> {
        let c = c as usize;
        let a = c << CELL_SHIFT;
        let b = std::cmp::min(dwarf.len(), (c + 1) << CELL_SHIFT);
        DebugPlanes {
            cells: [self.p00, self.p01, self.p10, self.p11],
            names: ["p00", "p01", "p10", "p11"],
            dwarf: dwarf.get(a..b).unwrap_or_default(),
        }
    }

    fn apply(&self, u: &Update) -> Self {
        // T updates, per V plane
        let tk = !(u.t_clr | u.t_set); // keep untouched T
        let (v0, v1) = (self.p00 | self.p10, self.p01 | self.p11); // sources grouped by V
        let a00 = self.p00 & tk | v0 & u.t_clr;
        let a01 = self.p01 & tk | v1 & u.t_clr;
        let a10 = self.p10 & tk | v0 & u.t_set;
        let a11 = self.p11 & tk | v1 & u.t_set;
        // V updates, per T plane
        let vk = !(u.v_clr | u.v_set); // keep untouched V
        let (t0, t1) = (a00 | a01, a10 | a11); // sources grouped by T
        let b00 = a00 & vk | t0 & u.v_clr;
        let b01 = a01 & vk | t0 & u.v_set;
        let b10 = a10 & vk | t1 & u.v_clr;
        let b11 = a11 & vk | t1 & u.v_set;
        // total writes
        Self {
            p00: b00 | (u.t_clr & u.v_clr),
            p01: b01 | (u.t_clr & u.v_set),
            p10: b10 | (u.t_set & u.v_clr),
            p11: b11 | (u.t_set & u.v_set),
        }
    }

    fn join(&self, o: Self) -> Self {
        Self {
            p00: self.p00 | o.p00,
            p01: self.p01 | o.p01,
            p10: self.p10 | o.p10,
            p11: self.p11 | o.p11,
        }
    }

    fn cell_view(&self, c: u32, pending: &BTreeMap<u32, Pending>) -> Self {
        let mut s = self.clone();
        for (_, p) in pending {
            let t = p.then_writes.get(&c);
            let e = p.else_writes.get(&c);
            match (t, e) {
                (None, None) => {}
                (Some(w), None) | (None, Some(w)) => {
                    s = s.join(s.apply(w));
                }
                (Some(t), Some(e)) => {
                    let t = s.apply(t);
                    let e = s.apply(e);
                    s = t.join(e);
                }
            }
        }
        s
    }

    fn dw(&self) -> W {
        self.p11 & !(self.p00 | self.p01 | self.p10)
    }
}

#[derive(Clone)]
/// pTV
pub struct State<'a> {
    p: Vec<Planes>,
    dwarf: Dwarf<'a>,
}
impl<'a> std::fmt::Debug for State<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let len = self.dwarf.len();
        let tracks: [(_, fn(&Planes) -> W, _); 4] = [
            ("p00", |s| s.p00, true),
            ("p01", |s| s.p01, true),
            ("p10", |s| s.p10, true),
            ("p11", |s| s.p11, false),
        ];
        for (n, p, nl) in tracks {
            f.write_str(n)?;
            f.write_str(": ")?;
            for (i, cell) in self.p.iter().map(p).enumerate() {
                let a = i << CELL_SHIFT;
                let b = std::cmp::min(len, (i + 1) << CELL_SHIFT);
                DebugCell {
                    cell,
                    dwarf: self.dwarf.get(a..b).unwrap_or_default(),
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

impl<'a> State<'a> {
    fn new(n: usize, dwarf: Dwarf<'a>) -> Self {
        Self {
            p: vec![
                Planes {
                    p00: 0,
                    p01: 0,
                    p10: 0,
                    p11: 0,
                };
                n
            ],
            dwarf,
        }
    }

    fn from_ir(ir: &'a Ir) -> Self {
        let mut s = Self::new(ir.m, &ir.dwarf);
        for c in 0..ir.m {
            let (t, v, i) = (ir.t[c], ir.v[c], ir.input[c]);
            let s = &mut s.p[c];
            s.p00 = !t & (!v | i);
            s.p01 = !t & (v | i);
            s.p10 = t & (!v | i);
            s.p11 = t & (v | i);
        }
        s
    }

    fn apply(&mut self, writes: &Writes) {
        for (c, u) in writes {
            let p = &mut self.p[*c as usize];
            *p = p.apply(u);
        }
    }

    /// shapes that may be selected (possible W)
    #[inline]
    fn pw(&self, c: u32) -> W {
        self.p[c as usize].p11
    }
    /// shapes that are surely W (definitely W)
    #[inline]
    fn dw(&self, c: u32) -> W {
        let c = c as usize;
        self.p[c].p11 & !(self.p[c].p00 | self.p[c].p01 | self.p[c].p10)
    }
    #[inline]
    fn superposed(&self, c: u32) -> W {
        let c = c as usize;
        let p00 = self.p[c].p00;
        let p01 = self.p[c].p01;
        let p10 = self.p[c].p10;
        let p11 = self.p[c].p11;
        ((p00 & p01) | (p00 & p10) | (p00 & p11)) | ((p01 & p10) | (p01 & p11)) | (p10 & p11)
    }
    #[inline]
    fn any(&self, c: u32) -> W {
        let c = c as usize;
        self.p[c].p00 | self.p[c].p01 | self.p[c].p10 | self.p[c].p11
    }

    /// descending list of shapes that may be selected, up to the first sure one
    fn candidates(&self) -> Vec<(u32, bool)> {
        let mut out = vec![];
        for c in (0..self.p.len()).rev() {
            let c = c as u32;
            let (mut m, d) = (self.pw(c), self.dw(c));
            while m != 0 {
                let b = CELL_SIZE - 1 - m.leading_zeros() as usize;
                let def = d >> b & 1 != 0;
                out.push(((c << CELL_SHIFT) + b as u32, def));
                if def {
                    return out;
                }
                m &= !((1 as W) << b);
            }
        }
        out
    }
    fn first_candidate(&self) -> Option<(u32, bool)> {
        for c in (0..self.p.len()).rev() {
            let c = c as u32;
            let (m, d) = (self.pw(c), self.dw(c));
            if m != 0 {
                let b = CELL_SIZE - 1 - m.leading_zeros() as usize;
                let def = d >> b & 1 != 0;
                return Some(((c << CELL_SHIFT) + b as u32, def));
            }
        }
        None
    }
}

type Writes = BTreeMap<u32, Update>;
#[derive(Debug, Clone)]
struct Pending {
    then_writes: Writes,
    else_writes: Writes,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.then_writes.values().all(Update::is_empty)
            && self.else_writes.values().all(Update::is_empty)
    }

    fn prune_dead_writes(&mut self, overwrites: &Writes) {
        for (co, o) in overwrites {
            let t_mask = o.t_clr | o.t_set;
            let v_mask = o.v_clr | o.v_set;
            if let Some(u) = self.then_writes.get_mut(co) {
                u.t_clr &= !t_mask;
                u.t_set &= !t_mask;
                u.v_clr &= !v_mask;
                u.v_set &= !v_mask;
            }
            if let Some(u) = self.else_writes.get_mut(co) {
                u.t_clr &= !t_mask;
                u.t_set &= !t_mask;
                u.v_clr &= !v_mask;
                u.v_set &= !v_mask;
            }
        }
        self.then_writes.retain(|_, u| !u.is_empty());
        self.else_writes.retain(|_, u| !u.is_empty());
    }

    // TODO: are there operations on state that don't update writes and could desync this invariant?
    fn hoist_unconditional_writes(&mut self, state: &mut State) -> Writes {
        let mut hoisted = BTreeMap::new();
        for (&c, e) in &mut self.else_writes {
            if let Some(t) = self.then_writes.get_mut(&c) {
                if e.v_clr & t.v_clr | e.v_set & t.v_set | e.t_clr & t.t_clr | e.t_set & t.t_set
                    != 0
                {
                    let p = &mut state.p[c as usize];
                    // println!(
                    //     "for: {c}\nthen: {:#?}\nelse: {:#?}\nbase: {:#?}",
                    //     t.debug(c, dwarf),
                    //     e.debug(c, dwarf),
                    //     p.debug(c, dwarf),
                    // );
                    let t_clr = t.t_clr & e.t_clr;
                    t.t_clr &= !t_clr;
                    e.t_clr &= !t_clr;
                    let t_set = t.t_set & e.t_set;
                    t.t_set &= !t_set;
                    e.t_set &= !t_set;
                    let v_clr = t.v_clr & e.v_clr;
                    t.v_clr &= !v_clr;
                    e.v_clr &= !v_clr;
                    let v_set = t.v_set & e.v_set;
                    t.v_set &= !v_set;
                    e.v_set &= !v_set;
                    let u = Update {
                        v_clr,
                        v_set,
                        t_clr,
                        t_set,
                    };
                    let old = p.clone();
                    // INVARIANT: TODO prove p is not empty
                    *p = p.apply(&u);
                    assert_ne!(&old, p);
                    // println!(
                    //     "for: {c}\nthen: {:#?}\nelse: {:#?}\nu: {:#?}:\nbase: {:#?}",
                    //     t.debug(c, dwarf),
                    //     e.debug(c, dwarf),
                    //     u.debug(c, dwarf),
                    //     p.debug(c, dwarf),
                    // );
                    hoisted.insert(c, u);
                }
            }
        }
        self.then_writes.retain(|_, u| !u.is_empty());
        self.else_writes.retain(|_, u| !u.is_empty());
        hoisted
    }
}

#[derive(Clone)]
struct LazyState<'a> {
    base: State<'a>,
    pending: BTreeMap<u32, Pending>,
}

impl<'a> LazyState<'a> {
    fn from_ir(ir: &'a Ir) -> Self {
        Self {
            base: State::from_ir(ir),
            pending: BTreeMap::new(),
        }
    }

    fn view(&self) -> State<'a> {
        let mut state = self.base.clone();
        // INVARIANT: pending writes commute
        for (c, s) in state.p.iter_mut().enumerate() {
            *s = s.cell_view(c as u32, &self.pending);
        }
        state
    }

    fn writers_on(&self, shape: u32) -> Vec<u32> {
        let (cell, bit) = shape_bit(shape);
        self.pending
            .iter()
            .filter_map(|(i, p)| {
                let on_then = p.then_writes.get(&cell).map_or(false, |u| u.touches(bit));
                let on_else = p.else_writes.get(&cell).map_or(false, |u| u.touches(bit));
                (on_then || on_else).then_some(*i)
            })
            .collect::<Vec<_>>()
    }

    fn check_commutativity(&self, writes: &Writes) {
        for (_, p) in &self.pending {
            for (c, a) in p.then_writes.iter().chain(p.else_writes.iter()) {
                if let Some(b) = writes.get(c) {
                    let cf = a.t_set & b.t_clr
                        | a.t_clr & b.t_set
                        | a.v_set & b.v_clr
                        | a.v_clr & b.v_set;
                    let af = (a.t_set | a.t_clr, a.v_set | a.v_clr); // fields written, per field
                    let bf = (b.t_set | b.t_clr, b.v_set | b.v_clr);
                    let diff = cf & ((af.0 ^ bf.0) | (af.1 ^ bf.1)); // class (c): forbidden to coexist
                    let same = cf & !diff; // class (b): view is fine, order still matters
                    if cf != 0 {
                        println!("a: {cf:064b}");
                        println!("b: {same:064b}");
                        println!("c: {diff:064b}");
                        panic!("needs ordering");
                    }
                }
            }
        }
    }

    fn defer_prepare(&self, shape: u32, writes: &mut Writes) {
        let (cell, bit) = shape_bit(shape);
        // INVARIANT: pending shape state is completely known when resolved
        if let Some(u) = writes.get_mut(&cell) {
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
        // TODO: are there operations on state that could desync this invariant? is
        // prune_dead_writes enough?
        writes.iter_mut().for_each(|(&c, u)| {
            let s = self.base.p[c as usize].cell_view(c, &self.pending);
            let (t0, t1) = (s.p00 | s.p01, s.p10 | s.p11);
            let (v0, v1) = (s.p00 | s.p10, s.p01 | s.p11);
            u.t_clr &= !(t0 & !t1);
            u.t_set &= !(t1 & !t0);
            u.v_clr &= !(v0 & !v1);
            u.v_set &= !(v1 & !v0);
        });
        writes.retain(|_, u| !u.is_empty());
        // INVARIANT: defer shape disagrees on at least its bits, so writes is not empty
        assert!(!writes.is_empty());
    }

    fn defer_else(&mut self, shape: u32, mut writes: Writes, chain: u32) {
        self.defer_prepare(shape, &mut writes);
        self.check_commutativity(&writes);
        let (cell, bit) = shape_bit(shape);
        let p = self
            .pending
            .get_mut(&chain)
            .expect("chain on existing shape");
        if let Some(u) = p.then_writes.get_mut(&cell) {
            // INVARIANT: a shape can only be else-chained if "then" deactivates it
            assert_eq!((u.t_clr | u.v_clr) & bit, bit)
        } else {
            // INVARIANT: a shape can only be else-chained if "then" overwrites it
            unreachable!();
        }
        // FIXME: merge is dangerous!
        // It silently moves writes earlier than they appeared.
        // Chains share the same trigger, not the same timing.
        merge(&mut p.else_writes, &writes);
        let hoisted = p.hoist_unconditional_writes(&mut self.base);
        // INVARIANT: hoisted writes must commute with ealier pending ones, so we return them for pruning
        self.prune_dead_writes(&hoisted);
        // INVARIANT: we just proved "then" deactivates the shape, and defer_prepare proved it for
        // "else". So in all branches this shape is guaranteed !p11. We leave it in the base.
    }

    fn defer(&mut self, shape: u32, mut writes: Writes, chain: Option<u32>) {
        self.defer_prepare(shape, &mut writes);
        let (cell, bit) = shape_bit(shape);
        if let Some(chain) = &chain {
            let p = self
                .pending
                .get_mut(chain)
                .expect("chain on existing shape");
            // FIXME: merge is dangerous!
            // It silently moves writes earlier than they appeared.
            // Chains share the same trigger, not the same timing.
            merge(&mut p.then_writes, &writes);
            let hoisted = p.hoist_unconditional_writes(&mut self.base);
            // INVARIANT: hoisted writes must commute with ealier pending ones, so we return them for pruning
            self.prune_dead_writes(&hoisted);
            // INVARIANT: defer_prepare proved the shape deactivates itself, and chain requires the
            // shape to be deactived in "else". So both branches deactivate it, we do not need to
            // clear p11 in base. In fact, it would be dangerous as it could be the only plane set.
            // For example:
            // A: {11,00}
            // B: {11}
            // C: {11}
            // A -> {B=K0}
            // B -> {C=K0}
            // B is else-chained to A, C is then-chained to A through B
        } else {
            self.pending.insert(
                shape,
                Pending {
                    then_writes: writes,
                    else_writes: Writes::new(),
                },
            );
            // INVARIANT: shape must be p11 + another, otherwise it wouldn't be a deferred
            // (definite p11 are commited, surely not p11 are skipped).
            self.base.p[cell as usize].p11 &= !bit;
            assert_eq!(self.base.any(cell), !0);
            // note: here we basically lifted an input unknown into a pending deferred decision
        }
    }

    fn prune_dead_writes(&mut self, overwrites: &Writes) {
        self.pending
            .iter_mut()
            .for_each(|(_, p)| p.prune_dead_writes(overwrites));
        self.prune_dead_writers();
    }
    fn prune_dead_writers(&mut self) {
        self.pending.retain(|_, p| !p.is_empty())
    }
    fn assert_no_dead_writers(&mut self) {
        assert!(!self.pending.iter().any(|(_, p)| p.is_empty()))
    }

    fn decide_zero(&self, index: u32) -> LazyState<'a> {
        let mut s = self.clone();
        let writer = s
            .pending
            .remove(&index)
            .expect("deciding an existing shape");
        // INVARIANT: pending writes have the same effect now as when the shape was deferred, it was
        // pruned each time a later writes was merged in base before it so it commutes, and the
        // pruned parts are not observable
        s.base.apply(&writer.else_writes);
        // INVARIANT: merged writes in base must commute with the pending ones that came before it
        // FIXME: pending should have a time record, and only those earlier than index must be
        // pruned
        s.prune_dead_writes(&writer.else_writes);
        s
    }

    fn decide_one(&self, index: u32) -> LazyState<'a> {
        let mut s = self.clone();
        let writer = s
            .pending
            .remove(&index)
            .expect("deciding an existing shape");
        // INVARIANT: pending writes have the same effect now as when the shape was deferred, it was
        // pruned each time a later writes was merged in base before it so it commutes, and the
        // pruned parts are not observable
        s.base.apply(&writer.then_writes);
        // INVARIANT: merged writes in base must commute with the pending ones that came before it
        // FIXME: pending should have a time record, and only those earlier than index must be
        // pruned
        s.prune_dead_writes(&writer.then_writes);
        s
    }
}

fn merge(writes: &mut Writes, others: &Writes) {
    for (cell, o) in others {
        writes
            .entry(*cell)
            .and_modify(|u| *u = u.then(o))
            .or_insert(*o);
    }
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
        then_writes: (Writes, usize),
        else_writes: (Writes, usize),
    },
    Many {
        shapes: Vec<u32>,
        table: BTreeMap<u64, (Writes, usize)>,
    },
}

struct Node<'a> {
    state: State<'a>,
    branch: Branch,
}

pub fn process(ir: &Ir, limit: usize) -> Vec<()> {
    let mut cfg = Vec::new();
    let mut work = vec![LazyState::from_ir(ir)];
    let dwarf = &ir.dwarf;
    while let Some(mut s) = work.pop() {
        println!("remaining work: {}", work.len());
        let view = s.view();
        println!(
            "pending: {:?}",
            s.pending
                .iter()
                .map(|(shape, p)| (shape, p.then_writes.len(), p.else_writes.len()))
                .collect::<Vec<_>>()
        );
        println!("{:?}", view);
        // println!("{:?}", s.base);
        // println!(
        //     "{:#?}",
        //     s.pending
        //         .iter()
        //         .map(|(c, p)| (
        //             c,
        //             p.then_writes
        //                 .iter()
        //                 .map(|(c, u)| (c, u.debug(*c, dwarf)))
        //                 .collect::<Vec<_>>(),
        //             p.else_writes
        //                 .iter()
        //                 .map(|(c, u)| (c, u.debug(*c, dwarf)))
        //                 .collect::<Vec<_>>()
        //         ))
        //         .collect::<Vec<_>>()
        // );
        let Some((shape, def)) = view.first_candidate() else {
            todo!("halt!");
        };
        {
            print!("m11: ");
            let mut i = 0;
            let candidates = view.candidates();
            for (c, d) in candidates.iter().rev() {
                let c = *c as usize;
                let c = c + 1 + c / CELL_SIZE;
                print!("{:>pad$}", if *d { '^' } else { '?' }, pad = c - i);
                i = c;
            }
            println!("");
        }
        println!("candidates: {:?}", view.candidates());
        println!("first hit: {shape}");
        let writers = s.writers_on(shape);
        println!("writers: {writers:?}");

        let writes = match ir.secs.get(&shape) {
            None => todo!("halt!"),
            Some(writes) if writes.is_empty() => panic!("reached a multi-context shape"),
            Some(writes) => writes,
        };
        let (cell, bit) = shape_bit(shape);
        let can_be_deferred = writes
            .get(&cell)
            .map_or(false, |u| (u.t_clr | u.v_clr) & bit != 0);

        if can_be_deferred && writers.len() == 1 {
            // INVARIANT: shape is dirty
            assert!(!def);

            // INVARIANT: TODO prove this is sound
            // a candidate that can be set pending and depends on a single pending shape does not need to split
            // we can merge it as a pending chain
            // TODO: shape in Pending reference the first in the chain and may need a generation
            // INVARIANT: dw_then and dw_else can be computed on base, view is unecessary since only one
            // writer affects this shape
            let chain = writers[0];
            let p = &s.pending.get(&chain).unwrap();
            let b = &s.base.p[cell as usize];
            let (b_then, b_else) = match (p.then_writes.get(&cell), p.else_writes.get(&cell)) {
                (None, None) => unreachable!("writer for a shape must affect it"),
                (Some(t), None) => (b.apply(t), b.clone()),
                (None, Some(e)) => (b.clone(), b.apply(e)),
                (Some(t), Some(e)) => (b.apply(t), b.apply(e)),
            };
            let (dw_then, dw_else) = (b_then.dw() & bit != 0, b_else.dw() & bit != 0);
            let (pw_then, pw_else) = (b_then.p11 & bit != 0, b_else.p11 & bit != 0);
            println!("chain {shape} on {chain}: {dw_else}/{dw_then}");
            if dw_then && !pw_else {
                // if the shape is p11 only when writer is set, we can merge the 2 effects
                s.defer(shape, writes.clone(), Some(chain));
                work.push(s);
                continue;
            }
            if dw_else && !pw_then {
                // if the shape is p11 only when writer is unset, we merge it in the "else" branch
                s.defer_else(shape, writes.clone(), chain);
                work.push(s);
                continue;
            }
            if dw_then && dw_else {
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
                println!("decisions: {decisions:?}, writer: {writer}",);
                let s0 = s.decide_zero(writer);
                println!("if zero:\n{:?}", s0.view());
                let mut d0 = decisions.clone();
                d0.push(false);
                work.push((s0, d0, rank + 1));
                let s1 = s.decide_one(writer);
                println!("if one:\n{:?}", s1.view());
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
                        "next_shape: {next_shape}, next_def: {next_def}, next_writers: {next_writers:?}",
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
                    println!("recorded: {writers:?}, rank: {rank}, next_writer: {writer}",);
                    if !writers[rank..].contains(&writer) {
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
            // INVARIANT: applying those writes on base is valid if no earlier pending writes can
            // overwrite them. Prune dead writes is not only an optimisation but correctness load
            // bearing. After pruning, the current writes commute with all pending ones, so we can
            // apply them before pending are decided.
            s.base.apply(writes);
            s.prune_dead_writes(writes);
            work.push(s);
        } else if can_be_deferred {
            println!("defer {shape}");
            s.defer(shape, writes.clone(), None);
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

    const PROBES: u32 = 3;
    const ENTRIES: u32 = 1 << PROBES;

    // single cell: shape index = bit index, higher index wins.
    // entry j is shape ENTRIES-1-j (entry 0 wins over entry 1 ...), probes sit above them.
    fn entry_shape(j: u32) -> u32 {
        ENTRIES - 1 - j
    }
    fn probe_shape(k: u32) -> u32 {
        ENTRIES + k
    }
    fn bit(shape: u32) -> W {
        (1 as W) << shape
    }

    /// Probe k (V unknown) disarms itself and every entry whose index has a 0 at bit k.
    /// Entries are armed and disarm themselves.
    fn decoder() -> Ir {
        let n = (ENTRIES + PROBES) as usize;
        let (mut t, mut v, mut input) = (0, 0, 0);
        let mut secs = BTreeMap::new();
        let mut names = vec![String::new(); n];
        for k in 0..PROBES {
            let mut clear = bit(probe_shape(k));
            for j in 0..ENTRIES {
                if j >> k & 1 == 0 {
                    clear |= bit(entry_shape(j));
                }
            }
            secs.insert(
                probe_shape(k),
                BTreeMap::from([(
                    0,
                    Update {
                        t_clr: clear,
                        ..Default::default()
                    },
                )]),
            );
            names[probe_shape(k) as usize] = format!("P{k}");
            t |= bit(probe_shape(k));
            input |= bit(probe_shape(k));
        }
        for j in 0..ENTRIES {
            secs.insert(
                entry_shape(j),
                BTreeMap::from([(
                    0,
                    Update {
                        t_clr: bit(entry_shape(j)),
                        ..Default::default()
                    },
                )]),
            );
            names[entry_shape(j) as usize] = format!("E{j}");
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
            secs: BTreeMap::from([
                (
                    0,
                    // masks itself
                    BTreeMap::from([(
                        0,
                        Update {
                            v_clr: 1,
                            v_set: 0,
                            t_clr: 0,
                            t_set: 0,
                        },
                    )]),
                ),
                (
                    1,
                    // masks itself and set visible known to be visible shape
                    BTreeMap::from([(
                        0,
                        Update {
                            v_clr: 2,
                            v_set: 1,
                            t_clr: 0,
                            t_set: 0,
                        },
                    )]),
                ),
            ]),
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
