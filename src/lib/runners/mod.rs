pub mod basic;
pub mod machine;
pub mod minimal;

use crate::{
    render::{Canvas, CanvasStore, CharTerm, PixelStore},
    Color, Slide,
};

pub type RunnerError = &'static str;

pub enum ClickResult {
    Halt,
    Update,
    Continue,
}
impl ClickResult {
    pub fn unwrap(&self) {
        if let ClickResult::Halt = self {
            panic!();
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
}

pub trait Runner: Sized {
    type Under;

    fn new(slide: Slide, x: f32, y: f32) -> Result<Self, RunnerError>;
    fn click(&mut self, x: f32, y: f32) -> ClickResult;
    fn under(&mut self, x: f32, y: f32) -> Option<Self::Under>;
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

impl<T: Runner> DynRunner for T {
    fn click(&mut self, x: f32, y: f32) -> ClickResult {
        self.click(x, y)
    }
    fn render_flat(&self, scale: f32, background: Color) -> Canvas<Color> {
        self.render_flat(scale, background)
    }
    fn render_term(&self, scale: f32, background: Color) -> Canvas<CharTerm<Color>> {
        self.render_term(scale, background)
    }
    fn iters(&self) -> usize {
        self.iters()
    }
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
    fn b<R: Runner + 'static>(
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
