pub mod basic;
pub mod minimal;
//pub mod machine;

use crate::{
    render::{Canvas, CanvasStore, CharTerm, PixelStore},
    scenario::Observe,
    Color, Referer, Slide,
};

pub type RunnerError = &'static str;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickResult {
    Halt,
    Update,
    Continue,
}
impl ClickResult {
    pub fn unwrap(&self) {
        if let ClickResult::Halt = self {
            panic!("Halt");
        }
    }
}
impl From<Option<bool>> for ClickResult {
    fn from(v: Option<bool>) -> Self {
        match v {
            Some(false) => Self::Continue,
            None | Some(true) => Self::Update,
        }
    }
}

pub trait DynRunner {
    fn click(&mut self, x: f32, y: f32) -> ClickResult;
    fn render_flat(&self, scale: f32, background: Color) -> Canvas<Color>;
    fn render_term(&self, scale: f32, background: Color) -> Canvas<CharTerm<Color>>;
    fn iters(&self) -> usize;
    fn is_visible(&self, referer: Referer) -> bool;
    fn under(&mut self, x: f32, y: f32) -> Option<Referer>;
}

pub trait Runner: Sized {
    type Under;

    fn new_raw(slide: Slide, x: f32, y: f32) -> Result<Self, RunnerError>;
    fn new(slide: Slide, x: f32, y: f32) -> Result<Self, RunnerError> {
        let mut s = Self::new_raw(slide, x, y)?;
        // run the first sequence from main which doesn't wait for a click
        _ = s.run(None);
        Ok(s)
    }
    fn under(&mut self, x: f32, y: f32) -> Option<Self::Under>;
    fn run(&mut self, target: Option<Self::Under>) -> ClickResult;
    fn click(&mut self, x: f32, y: f32) -> ClickResult {
        let under = self.under(x, y);
        self.run(under)
    }
    fn render<P: PixelStore<Brush = Color>, C: CanvasStore<P>>(
        &self,
        scale: f32,
        background: Color,
    ) -> C;
    fn render_flat(&self, scale: f32, background: Color) -> Canvas<Color> {
        self.render(scale, background)
    }
    fn render_term(&self, scale: f32, background: Color) -> Canvas<CharTerm<Color>> {
        self.render(scale, background)
    }
    fn iters(&self) -> usize {
        0
    }
}

impl<T: Runner + Observe> DynRunner for T {
    fn click(&mut self, x: f32, y: f32) -> ClickResult {
        Runner::click(self, x, y)
    }
    fn render_flat(&self, scale: f32, background: Color) -> Canvas<Color> {
        Runner::render_flat(self, scale, background)
    }
    fn render_term(&self, scale: f32, background: Color) -> Canvas<CharTerm<Color>> {
        Runner::render_term(self, scale, background)
    }
    fn iters(&self) -> usize {
        Runner::iters(self)
    }
    fn is_visible(&self, referer: Referer) -> bool {
        Observe::is_visible(self, referer)
    }
    fn under(&mut self, x: f32, y: f32) -> Option<Referer> {
        Observe::under_referer(self, x, y)
    }
}

pub fn checksum(runner: &dyn DynRunner) -> u64 {
    // FNV-1a over the final frame
    let canvas = runner.render_flat(1., Color::WHITE);
    let mut h = 0xcbf29ce484222325u64;
    for p in &canvas.pixels {
        for b in [p.r, p.g, p.b] {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
    h
}

#[macro_export]
macro_rules! update_iters {
    ($iters:expr, $v:expr) => {
        #[cfg(feature = "count_iters")]
        {
            $iters += $v
        }
        #[cfg(not(feature = "count_iters"))]
        {
            _ = &($iters);
            _ = &($v);
        }
    };
}
pub use crate::update_iters;

pub type Builder = fn(Slide, (f32, f32)) -> Result<Box<dyn DynRunner>, RunnerError>;

pub fn all() -> Vec<(&'static str, Builder)> {
    use basic::{PresentationCached, PresentationFiltered, PresentationRaw};
    fn b<R: DynRunner + 'static>(
        r: Result<R, RunnerError>,
    ) -> Result<Box<dyn DynRunner>, RunnerError> {
        Ok(Box::new(r?))
    }
    vec![
        ("basic/raw", |s, (x, y)| b(PresentationRaw::new(s, x, y))),
        ("basic/cached", |s, (x, y)| {
            b(PresentationCached::new(s, x, y))
        }),
        ("basic/filtered", |s, (x, y)| {
            b(PresentationFiltered::new(s, x, y))
        }),
        ("minimal", |s, (x, y)| {
            b(minimal::Presentation::new(s, x, y))
        }),
    ]
}
