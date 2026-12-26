#![allow(clippy::needless_range_loop)]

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
