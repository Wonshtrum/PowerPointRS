pub mod basic;
pub mod minimal;

use crate::{render::Canvas, Color, Slide};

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

pub trait Runner: Sized {
    type Under;

    fn new(slide: Slide, x: f32, y: f32) -> Result<Self, RunnerError>;
    fn click(&mut self, x: f32, y: f32) -> ClickResult;
    fn under(&mut self, x: f32, y: f32) -> Option<Self::Under>;
    fn render(&self, scale: f32, background: Color) -> Canvas<Color>;
    fn iters(&self) -> usize {
        0
    }
}
