#![allow(clippy::needless_range_loop)]

use crate::scenario::Family;

mod brainfuck;
mod cpu;
mod life;
mod rule110;
mod sort;
mod test;
mod wireworld;

pub use brainfuck::brainfuck;
pub use cpu::cpu;
pub use life::life;
pub use rule110::rule110;
pub use sort::sort;
pub use test::test;
pub use wireworld::wireworld;

pub const FAMILIES: &[Family] = &[
    Family {
        name: "rule110",
        params: &["rows", "cols"],
        presets: &[&[20, 20], &[40, 40], &[60, 60], &[120, 120]],
        build: |v| rule110(v[0], v[1]),
    },
    Family {
        name: "life",
        params: &["rows", "cols"],
        presets: &[&[20, 36], &[50, 100]],
        build: |v| life(v[0], v[1]),
    },
    Family {
        name: "wireworld",
        params: &["rows", "cols"],
        presets: &[&[20, 20], &[40, 40], &[60, 60]],
        build: |v| wireworld(v[0], v[1]),
    },
    Family {
        name: "cpu",
        params: &["bytes"],
        presets: &[&[16], &[65536]],
        build: |v| cpu(v[0]),
    },
    Family {
        name: "brainfuck",
        params: &["cells", "words", "chars", "bits", "depth"],
        presets: &[&[65, 10, 15, 6, 3], &[100, 100, 100, 8, 8]],
        build: |v| brainfuck(v[0], v[1], v[2], v[3], v[4]),
    },
];
