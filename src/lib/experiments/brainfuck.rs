use crate::{
    anim,
    scenario::{Case, Input, Scenario},
    shape, Area, Referer, Slide,
};

const W: f32 = 2.;
const TX: f32 = 0.;
const TY: f32 = 50.;

const SYMBOLS: &str = "+-<>[].,";
const PUSH: usize = 4;
const POP: usize = 5;
const ALPHABET: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

const PROGRAMS: [&str; 5] = [
    "++++++[>[++++++>]+[<]>-]>>>--.>+.<++++..<-.<<-.>+.>.+++.>.>-.",
    ",[>[++++++>]+[<]>-]>>>--.>+.<++++..<-.<<-.>+.>.+++.>.>-.",
    "[->+<]",
    "[[-]+]",
    ",.>,.",
];

/// (up, down) buttons
type Stack = Vec<(Option<Referer>, Option<Referer>)>;

struct Bit {
    not_zero: Referer,
    zero: Referer,
    one: Referer,
    next0: Referer,
    next1: Referer,
}

struct Word {
    bits: Vec<Bit>,
    inc: Referer,
    dec: Referer,
    left: Referer,
    right: Referer,
    test: Referer,
    set: Referer,
}

impl Word {
    fn controls(&self) -> [Referer; 6] {
        [
            self.set, self.inc, self.dec, self.left, self.right, self.test,
        ]
    }
}

struct Cell {
    cycle: Referer,
    place: Referer,
    next: Referer,
    skip: Referer,
    symbols: Vec<Referer>,
    stack: Stack,
}

struct Char {
    symbols: Vec<Referer>,
    save: Referer,
}

#[rustfmt::skip]
fn bit(s: &mut Slide, x: f32, y: f32) -> Bit {
    let not_zero = shape!(@s, 0., y, W/2., W, z=(-4), c=(255, 0, 255));
    let zero = shape!(@s, x, y, W, W, t="0");
    let one = shape!(@s, x, y, W, W, t="1");
    anim!(@s, not_zero => Appear, on=zero);
    anim!(@s, one => Appear, on=zero);
    anim!(@s, zero => Disappear, on=zero);
    anim!(@s, not_zero => Disappear, on=one);
    anim!(@s, zero => Appear, on=one);
    anim!(@s, one => Disappear, on=one);
    let next0 = shape!(@s, x, y, W, W, z=(1), t="0-");
    let next1 = shape!(@s, x, y, W, W, z=(1), t="1+");
    anim!(@s, next1 => Target(TX, TY), on=one);
    anim!(@s, next0 => Target(TX, TY), on=zero);
    anim!(@s, next1 => Place, on=next1);
    anim!(@s, next0 => Place, on=next0);
    Bit { not_zero, zero, one, next0, next1 }
}

#[rustfmt::skip]
fn word(s: &mut Slide, x: f32, y: f32, n_bits: usize) -> Word {
    // words are vertical, most significant bit on top
    let mut bits: Vec<Bit> = Vec::with_capacity(n_bits);
    for i in 0..n_bits {
        let b = bit(s, x, y + W*i as f32);
        if let Some(prev) = bits.last() {
            for next in [b.next0, b.next1] {
                anim!(@s, prev.zero => Target(TX, TY), on=next);
                anim!(@s, prev.one => Target(TX, TY), on=next);
            }
        }
        bits.push(b);
    }
    let at = |k: usize| y + W*(n_bits + k) as f32;
    let inc   = shape!(@s, x, at(0), W, W, z=(-1), c=(0, 255, 0), t="I");
    let dec   = shape!(@s, x, at(1), W, W, z=(-1), c=(255, 0, 0), t="D");
    let left  = shape!(@s, x, at(2), W, W, z=(-1), c=(0, 0, 255), t="<");
    let right = shape!(@s, x, at(2), W, W, z=(-1), c=(0, 0, 255), t=">");
    let reset = shape!(@s, x, at(3), W, W, z=(-1), c=(120, 120, 120), t="R");
    let test  = shape!(@s, x, at(4), W, W, z=(-1), c=(255, 0, 255), t="T");
    let set   = shape!(@s, x, at(5), W, W, z=(-1), c=(255, 255, 0), n="STOP", t="I");
    let word = Word { bits, inc, dec, left, right, test, set };

    anim!(@s, reset => Place, on=reset);
    for control in word.controls() {
        anim!(@s, control => Place, on=left);
        anim!(@s, control => Place, on=right);
    }
    for (i, b) in word.bits.iter().enumerate() {
        anim!(@s, b.next0 => Place, on=reset);
        anim!(@s, b.next1 => Place, on=reset);
        anim!(@s, b.next1 => Appear, on=inc);
        anim!(@s, b.next0 => Appear, on=dec);
        anim!(@s, b.next0 => Disappear, on=inc);
        anim!(@s, b.next1 => Disappear, on=dec);
        anim!(@s, b.not_zero => Target(TX, TY), on=test);
        let ty = TY + (i as f32 - n_bits as f32)*W;
        for trigger in [set, b.zero, b.one] {
            anim!(@s, b.zero => Target(TX, ty), on=trigger);
            anim!(@s, b.one => Target(TX, ty), on=trigger);
        }
    }
    let lsb = word.bits.last().unwrap();
    for target in [lsb.one, lsb.zero, reset] {
        anim!(@s, target => Target(TX, TY), on=inc);
        anim!(@s, target => Target(TX, TY), on=dec);
    }
    word
}

/// Wires the push/pop buttons of a call stack counter
#[rustfmt::skip]
fn wire_stack(s: &mut Slide, stack: &Stack) {
    let n = stack.len();
    for i in 0..n {
        let (up, down) = stack[i];
        if i < n-1 {
            let up = up.unwrap();
            let (next_up, next_down) = stack[i+1];
            if i + 2 < n {
                anim!(@s, next_up.unwrap() => Appear, on=up);
                anim!(@s, next_up.unwrap() => Place, on=up);
            }
            anim!(@s, next_down.unwrap() => Appear, on=up);
            anim!(@s, next_down.unwrap() => Place, on=up);
            anim!(@s, up => Disappear, on=up);
            if i > 0 {
                anim!(@s, down.unwrap() => Disappear, on=up);
            }
        }
        if i > 0 {
            let down = down.unwrap();
            let (prev_up, prev_down) = stack[i-1];
            anim!(@s, prev_up.unwrap() => Appear, on=down);
            if i > 1 {
                anim!(@s, prev_down.unwrap() => Appear, on=down);
                anim!(@s, prev_down.unwrap() => Place, on=down);
            }
            anim!(@s, prev_up.unwrap() => Place, on=down);
            if i < n-1 {
                anim!(@s, up.unwrap() => Disappear, on=down);
            }
            anim!(@s, down => Disappear, on=down);
        }
    }
}

#[rustfmt::skip]
fn cell(s: &mut Slide, x: f32, y: f32, n_stack: usize) -> Cell {
    let cycle = shape!(@s, x, y + W, W, W);
    let place = shape!(@s, x, y + W*2., W, W, z=(2), c=(0, 0, 255), n="UPDATE");
    let next = shape!(@s, x, y + W*3., W, W, c=(255, 0, 255));
    let skip = shape!(@s, x, y + W*4., W, W, z=(-1), c=(255, 128, 0), t="[");
    let symbols = SYMBOLS.chars().map(|symbol| {
        let z = if symbol == '[' || symbol == ']' { -4 } else { 0 };
        shape!(@s, x, y, W, W, z=(z), t=symbol)
    }).collect::<Vec<_>>();
    let stack: Stack = (0..n_stack).map(|i| {
        let y = y - W*(i + 1) as f32;
        let up = (i != n_stack-1).then(|| shape!(@s, x, y, W/2., W, c=(255, 0, 255), t="^"));
        let down = (i != 0).then(|| shape!(@s, x + W/2., y, W/2., W, c=(255, 0, 255), t="v"));
        (up, down)
    }).collect();

    for (i, symbol) in symbols.iter().enumerate() {
        anim!(@s, symbol => Appear, c=true, on=cycle);
        anim!(@s, symbol => Target(TX, TY), on=place);
        if i > 0 {
            anim!(@s, symbols[i-1] => Disappear, on=cycle);
        }
    }
    wire_stack(s, &stack);
    anim!(@s, stack[0].0.unwrap() => Target(TX, TY), on=symbols[PUSH]);
    anim!(@s, skip => Target(TX, TY), on=symbols[PUSH]);
    anim!(@s, next => Target(TX, TY), on=stack[1].1.unwrap());
    anim!(@s, place => Target(TX, TY), on=next);
    anim!(@s, skip => Disappear, on=next);
    anim!(@s, place => Place, on=place);
    anim!(@s, next => Place, on=next);
    anim!(@s, skip => Place, on=skip);
    Cell { cycle, place, next, skip, symbols, stack }
}

#[rustfmt::skip]
fn character(s: &mut Slide, x: f32, y: f32, w: f32, controllers: &[Referer]) -> Char {
    let symbols = ALPHABET.chars().map(|c| shape!(@s, x, y, w, w, t=c)).collect::<Vec<_>>();
    let save = shape!(@s, x, y + w, w, w, c=(0, 255, 0));
    let reveal = shape!(@s, TX, TY, w, w, z=(3), c=(128, 128, 128));
    for (i, symbol) in symbols.iter().enumerate() {
        anim!(@s, symbol => Mark, on=save);
        for (j, bit) in controllers.iter().enumerate() {
            if i & (1 << j) == 0 {
                anim!(@s, symbol => Path(0., -w), on=bit);
            }
        }
        anim!(@s, symbol => Target(0., 0.), on=reveal);
    }
    anim!(@s, save => Appear, on=reveal);
    anim!(@s, save => Target(TX, TY), on=reveal);
    anim!(@s, reveal => Disappear, on=reveal);
    Char { symbols, save }
}

/// `depth` is the maximum nesting of loops
#[rustfmt::skip]
pub fn brainfuck(n_cells: usize, n_words: usize, n_chars: usize, n_bits: usize, depth: usize) -> Scenario {
    assert!(n_cells > 0 && n_words > 0 && n_bits > 0 && depth > 0);
    let n_stack = depth + 1;
    let width = (10. + W*n_cells as f32)
        .max(10. + W*n_chars as f32)
        .max(10. + W*n_words as f32)
        .max(110.) + 2.;
    let mut s = Slide::new(width, TY + W*11.);

    let start = shape!(@s, TX, TY, W, W, z=(-5), c=(0, 255, 0), n="UPDATE", t="S");
    let stop = shape!(@s, TX, TY, W, W, z=(4), c=(128, 128, 128), n="STOP", t="#");
    anim!(@s, stop => Place, on=stop);

    let cells = (0..n_cells).map(|i| cell(&mut s, 10. + W*i as f32, TY, n_stack)).collect::<Vec<_>>();
    let words = (0..n_words).map(|i| word(&mut s, 10. + W*i as f32, 14., n_bits)).collect::<Vec<_>>();
    let char_controllers = (0..n_bits)
        .map(|i| shape!(@s, 10. + W*i as f32, 6. + W, W, W, z=(-4), c=(255, 255, 0)))
        .collect::<Vec<_>>();
    let chars = (0..n_chars)
        .map(|i| character(&mut s, 10. + W*i as f32, 6., W, &char_controllers))
        .collect::<Vec<_>>();

    let buttons = SYMBOLS.chars().enumerate()
        .map(|(i, c)| shape!(@s, W*i as f32, 0., W, W, z=(-3), c=(255, 0, 0), t=c))
        .collect::<Vec<_>>();
    let [inc, dec, left, right, push, pop, out, input] = &buttons[..] else { unreachable!() };

    let n = SYMBOLS.len() as f32 - 1.;
    let at = |k: f32| (n + k)*W;
    let enter = shape!(@s, TX, TY - (n_bits + 1) as f32*W, W, W, z=(1), c=(255, 0, 0), t="E");
    let reset = shape!(@s, at(1.) + 1., 0., W, W, z=(-3), c=(255, 0, 0), t="R");
    let loop_ = shape!(@s, at(2.) + 2., 0., W, W, z=(-3), c=(255, 0, 0), t="L");
    let skip = shape!(@s, at(3.) + 3., 0., W, W, z=(-3), c=(255, 128, 0), t="S");
    let cover = shape!(@s, at(4.) + 3., 0., W, W, z=(-3), c=(255, 128, 0), t="C");
    let reset_cover = shape!(@s, at(5.) + 3., 0., W, W, z=(-3), c=(255, 128, 0), t="R");

    let mut covers: Stack = (0..n_stack).rev().map(|j| {
        let x = at(5. + j as f32) + 3.;
        let up = (j != n_stack-1).then(|| shape!(@s, x + W/2., 0., W/2., W, z=(-3), c=(255, 128, 0), t="^"));
        let down = (j != 0).then(|| shape!(@s, x, 0., W/2., W, z=(-3), c=(255, 128, 0), t="v"));
        (up, down)
    }).collect();
    covers.reverse();

    wire_stack(&mut s, &covers);
    for (i, (up, down)) in covers.iter().enumerate() {
        if let Some(up) = up {
            anim!(@s, up => Target(TX, TY), on=skip);
            if i > 0 {
                anim!(@s, reset_cover => Target(TX, TY), on=up);
            }
        }
        if let Some(down) = down {
            anim!(@s, down => Target(TX, TY), on=pop);
            if i > 1 {
                anim!(@s, reset_cover => Target(TX, TY), on=down);
            }
        }
    }
    for button in [enter, reset, loop_, skip, cover, reset_cover] {
        anim!(@s, button => Place, on=button);
    }
    anim!(@s, reset => Target(TX, TY), on=reset_cover);
    anim!(@s, cover => Appear, on=covers[0].0.unwrap());
    anim!(@s, cover => Disappear, on=covers[1].1.unwrap());
    anim!(@s, enter => Disappear, on=enter);

    for (i, c) in chars.iter().enumerate() {
        if i > 0 {
            let prev = chars[i-1].save;
            anim!(@s, c.save => Appear, on=prev);
            anim!(@s, c.save => Place, on=prev);
        }
        anim!(@s, c.save => Disappear, on=c.save);
        anim!(@s, c.save => Target(TX, TY), on=out);
        for symbol in &c.symbols {
            anim!(@s, symbol => Place, on=out);
        }
    }
    for bit in &char_controllers {
        anim!(@s, bit => Appear, on=out);
        anim!(@s, bit => Place, on=bit);
        anim!(@s, loop_ => Place, on=bit);
        anim!(@s, bit => Disappear, on=reset);
        anim!(@s, bit => Place, on=reset);
    }

    let mut toggles = vec![];
    for (i, cell) in cells.iter().enumerate() {
        toggles.push(cell.cycle);
        for (j, symbol) in cell.symbols.iter().enumerate() {
            anim!(@s, symbol => Place, on=symbol);
            if j != POP && j != PUSH {
                anim!(@s, symbol => Place, on=cover);
            } else {
                anim!(@s, cover => Place, on=symbol);
            }
        }
        for (j, (up, down)) in cell.stack.iter().enumerate() {
            if let Some(up) = up {
                anim!(@s, up => Place, on=reset_cover);
                if j > 0 {
                    anim!(@s, up => Target(TX, TY), on=push);
                }
            }
            if let Some(down) = down {
                anim!(@s, down => Target(TX, TY), on=pop);
                anim!(@s, down => Place, on=reset_cover);
            }
        }
        for (button, symbol) in buttons.iter().zip(cell.symbols.iter()) {
            anim!(@s, button => Target(TX, TY), on=symbol);
        }
        anim!(@s, skip => Target(TX, TY), on=cell.skip);
        if let Some(next_cell) = cells.get(i + 1) {
            anim!(@s, next_cell.place => Target(TX, TY), on=cell.place);
            anim!(@s, next_cell.place => Place, on=loop_);
            anim!(@s, cell.skip => Appear, on=next_cell.place);
            anim!(@s, cell.skip => Place, on=next_cell.place);
            anim!(@s, cover => Target(TX, TY), on=next_cell.place);
        }
        anim!(@s, cell.next => Appear, on=loop_);
        anim!(@s, cell.next => Place, on=loop_);
        anim!(@s, cell.next => Disappear, on=pop);
    }
    for button in &buttons {
        anim!(@s, button => Place, on=button);
    }

    for (i, w) in words.iter().enumerate() {
        let to_left = &words[(i + n_words - 1) % n_words];
        let to_right = &words[(i + 1) % n_words];
        anim!(@s, w.inc => Appear, on=inc);
        anim!(@s, w.dec => Appear, on=dec);
        anim!(@s, w.left => Appear, on=left);
        anim!(@s, w.right => Appear, on=right);
        anim!(@s, w.test => Appear, on=pop);
        anim!(@s, w.test => Appear, on=out);
        anim!(@s, w.set => Appear, on=input);
        for (k, control) in w.controls().iter().enumerate() {
            anim!(@s, control => Target(TX, TY), on=to_right.left);
            anim!(@s, control => Target(TX, TY), on=to_left.right);
            anim!(@s, control => Disappear, on=reset);
            if k == 0 {
                anim!(@s, enter => Appear, on=control);
            } else {
                anim!(@s, reset => Target(TX, TY), on=control);
            }
        }
        for trigger in [w.inc, w.dec] {
            anim!(@s, enter => Appear, on=trigger);
            anim!(@s, enter => Target(TX, TY), on=trigger);
        }
        anim!(@s, w.set => Disappear, on=enter);

        for (b, char_bit) in w.bits.iter().zip(char_controllers.iter().rev()) {
            anim!(@s, loop_ => Target(TX, TY), on=b.not_zero);
            anim!(@s, b.not_zero => Place, on=b.not_zero);
            anim!(@s, b.not_zero => Place, on=reset);
            anim!(@s, b.one => Place, on=enter);
            anim!(@s, b.zero => Place, on=enter);
            anim!(@s, char_bit => Target(TX, TY), on=b.not_zero);
            anim!(@s, b.next0 => Disappear, on=start);
            anim!(@s, b.next1 => Disappear, on=start);
        }
    }

    anim!(@s, start => Disappear, on=start);
    anim!(@s, cover => Disappear, on=start);
    anim!(@s, words[n_words-1].right => Target(TX, TY), on=start);
    anim!(@s, cells[0].place => Target(TX, TY), on=start);

    let mut default = vec![];
    for (i, program) in PROGRAMS.iter().enumerate() {
        let line = shape!(@s, 10., TY + W*(5 + i) as f32, 100., W, t=program);
        for (cell, c) in cells.iter().zip(program.chars()) {
            let c = SYMBOLS.find(c).unwrap();
            if i == 0 {
                default.push(c as u8 + 1);
            }
            anim!(@s, cell.symbols[c] => Appear, on=line);
        }
    }

    let inputs = toggles.into_iter().map(|r| Input { at: s.area(r), max: 7 }).collect();
    Scenario {
        slide: s,
        inputs,
        default: Case(default),
        outputs: vec![],
        validate: None,
        target: Area::square(TX, TY, W/2.),
        done: None,
        clicks: 3100,
    }
}
