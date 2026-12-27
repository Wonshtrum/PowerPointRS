use crate::{
    runners::{ClickResult, DynRunner},
    Area, Referer, Slide,
};

pub trait Observe {
    fn is_visible(&self, r: Referer) -> bool;
    fn under_referer(&mut self, x: f32, y: f32) -> Option<Referer>;
}

/// Clicked from 0 to `max` times
#[derive(Clone, Copy)]
pub struct Input {
    pub at: Area,
    pub max: u8,
}

pub struct Run {}

/// Number of clicks for each input
#[derive(Clone, Debug)]
pub struct Case(pub Vec<u8>);
impl Case {
    pub fn short(&self) -> String {
        let i = self.0.iter().rposition(|&x| x != 0).unwrap_or(0);
        self.0
            .iter()
            .take(i + 1)
            .map(|x| (b'0' + x) as char)
            .collect::<String>()
    }
}

pub type Validate = Box<dyn Fn(&Case, &[bool]) -> Result<(), String>>;

struct SplitMix64(u64);
impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_bounded(&mut self, bound: u64) -> u64 {
        let mut m = u128::from(self.next_u64()) * u128::from(bound);
        let mut l = m as u64;
        if l < bound {
            let threshold = bound.wrapping_neg() % bound;
            while l < threshold {
                m = u128::from(self.next_u64()) * u128::from(bound);
                l = m as u64;
            }
        }
        (m >> 64) as u64
    }
}

pub struct Scenario {
    pub slide: Slide,
    pub inputs: Vec<Input>,
    /// the case used when none is given
    pub default: Case,
    pub outputs: Vec<Referer>,
    pub validate: Option<Validate>,

    pub target: Area,
    /// the run is over when this shape is the one under the target
    pub done: Option<Referer>,
    /// fixed number of clicks for benchmarks and `play`, so nothing else is measured
    pub clicks: usize,
}

impl Scenario {
    /// A scenario with a single case and no expected result
    pub fn no_io(slide: Slide, target: Area, clicks: usize) -> Self {
        Self {
            slide,
            inputs: Vec::new(),
            default: Case(Vec::new()),
            outputs: Vec::new(),
            validate: None,

            target,
            done: None,
            clicks,
        }
    }

    /// Number of distinct cases, `None` if it doesn't fit in a u64
    pub fn count(&self) -> Option<u64> {
        self.inputs
            .iter()
            .try_fold(1u64, |n, i| n.checked_mul(i.max as u64 + 1))
    }

    pub fn samples<'a>(&'a self, seed: u64, n: u64) -> impl std::iter::Iterator<Item = Case> + 'a {
        let mut rng = SplitMix64(seed);
        (0..n).map(move |_| {
            Case(
                self.inputs
                    .iter()
                    .map(|input| rng.next_bounded(input.max as u64 + 1) as u8)
                    .collect(),
            )
        })
    }

    /// The `n`th case, with `n < count()`
    pub fn case(&self, mut n: u64) -> Case {
        Case(
            self.inputs
                .iter()
                .map(|input| {
                    let base = input.max as u64 + 1;
                    let digit = n % base;
                    n /= base;
                    digit as u8
                })
                .collect(),
        )
    }

    /// Set the inputs according to case, should not be benchmarked
    pub fn prepare<R: DynRunner + ?Sized>(&self, runner: &mut R, case: &Case) {
        for (input, n) in self.inputs.iter().zip(&case.0) {
            let (x, y) = input.at.center();
            for _ in 0..*n {
                runner.click(x, y);
            }
        }
    }

    pub fn check(
        &self,
        runner: &mut dyn DynRunner,
        mut reference: Option<&mut dyn DynRunner>,
        case: &Case,
    ) -> Result<(), String> {
        fn click(
            runner: &mut dyn DynRunner,
            reference: &mut Option<&mut dyn DynRunner>,
            (x, y): (f32, f32),
        ) -> Result<bool, String> {
            let expected = if let Some(r) = reference {
                if r.under(x, y) != runner.under(x, y) {
                    return Err(format!("click sequence doens't match reference"));
                }
                Some(r.click(x, y))
            } else {
                None
            };
            let result = runner.click(x, y);
            if let Some(expected) = expected {
                if expected != result {
                    return Err(format!("click sequence doens't match reference"));
                }
            }
            Ok(result == ClickResult::Halt)
        }
        for (input, n) in self.inputs.iter().zip(&case.0) {
            for _ in 0..*n {
                click(runner, &mut reference, input.at.center())?;
            }
        }

        for _ in 0..self.clicks {
            if click(runner, &mut reference, self.target.top_left())? {
                break;
            }
        }

        let outputs: Vec<bool> = self.outputs.iter().map(|&r| runner.is_visible(r)).collect();
        match &self.validate {
            Some(validate) => validate(case, &outputs),
            None => Ok(()),
        }
    }
}

pub struct Family {
    pub name: &'static str,
    pub params: &'static [&'static str],
    /// values of the parameters for each entry of the default report
    pub presets: &'static [&'static [usize]],
    /// takes one value per parameter
    pub build: fn(&[usize]) -> Scenario,
}

impl Family {
    pub fn label(&self, values: &[usize]) -> String {
        let values: Vec<String> = values.iter().map(usize::to_string).collect();
        format!("{} {}", self.name, values.join("x"))
    }
}
