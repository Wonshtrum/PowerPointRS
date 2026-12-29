use std::{
    cmp::Reverse,
    fmt::{self, Write},
};

use crate::{
    filters::{Filter, CELL_SHIFT},
    render::{CanvasStore, PixelStore},
    runners::{update_iters, ClickResult, Runner, RunnerError},
    scenario::Observe,
    Color, Context, Effect, Preset, Referer, Shape, ShapeState, Slide, Timeline,
};

#[derive(Clone, Copy)]
pub enum Visibility {
    Hidden,
    Visible,
    Unknown,
}

impl Visibility {
    pub fn is_visible(&self) -> bool {
        matches!(self, Visibility::Unknown | Visibility::Visible)
    }
}

#[derive(Clone)]
#[repr(C)]
pub struct ShapeConstState {
    pub color: Color,
    pub x: f32,
    pub y: f32,
    pub text_off: u16,
    pub text_len: u16,
}

#[derive(Clone)]
#[repr(C)]
pub struct ShapeDynState {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub visibility: Visibility,
}

impl ShapeDynState {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }

    pub fn is_visible(&self) -> bool {
        self.visibility.is_visible()
    }
}

#[derive(Clone, Debug)]
pub struct CacheHit {
    pub x: f32,
    pub y: f32,
    pub index: usize,
}

#[derive(Clone, Debug)]
#[repr(C)]
pub struct CacheData {
    pub update: bool,
    pub start: usize,
    pub end: usize,
}

pub trait HitTest {
    fn new(total_size: usize) -> Self;
}

pub struct Raw;
impl HitTest for Raw {
    fn new(_total_size: usize) -> Self {
        Self
    }
}

pub struct Cached;
impl HitTest for Cached {
    fn new(_total_size: usize) -> Self {
        Self
    }
}

pub struct Filtered {
    pub filter: Filter,
}
impl HitTest for Filtered {
    fn new(total_size: usize) -> Self {
        Self {
            filter: Filter::new(total_size),
        }
    }
}

pub struct Presentation<H: HitTest> {
    pub states_dyn: Vec<ShapeDynState>,
    pub states_const: Vec<ShapeConstState>,
    pub text_data: Vec<u8>,
    pub trigger_update: Vec<bool>,
    pub referers: Vec<Referer>,
    /// referer of the original slide -> referer in this runner
    pub original: Vec<Referer>,
    pub timeline: Timeline,
    pub width: f32,
    pub height: f32,
    pub iters: usize,
    pub cache_hit: CacheHit,
    pub cache_data: CacheData,
    pub h: H,
}
pub type PresentationRaw = Presentation<Raw>;
pub type PresentationCached = Presentation<Cached>;
pub type PresentationFiltered = Presentation<Filtered>;

impl<H: HitTest> fmt::Debug for Presentation<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!(
            "cache_hit: {:?}\ncache_data: {:?}\n",
            self.cache_hit, self.cache_data,
        ))?;
        for state_dyn in &self.states_dyn {
            match state_dyn.visibility {
                Visibility::Visible => f.write_str("|=====================")?,
                Visibility::Hidden => f.write_str("|                     ")?,
                Visibility::Unknown => f.write_str("|~~~~~~~~~~~~~~~~~~~~~")?,
            }
        }
        f.write_str("|\n")?;
        for state_dyn in &self.states_dyn {
            f.write_fmt(format_args!(
                "| {:04} {:04} {:04} {:04} ",
                state_dyn.x, state_dyn.y, state_dyn.w, state_dyn.h
            ))?;
        }
        f.write_str("|\n")?;
        for referer in &self.referers {
            match referer {
                Referer::Shape(index) => f.write_fmt(format_args!("| Shape({index:08})     "))?,
                Referer::Group(index, size) => {
                    f.write_fmt(format_args!("| Group({index:08}, {size:02}) "))?
                }
            }
        }
        f.write_str("|\n")?;
        Ok(())
    }
}

impl<H: HitTest> Presentation<H> {
    pub fn common_new(mut slide: Slide) -> Result<Self, RunnerError> {
        slide.shapes.sort_by_key(|s| s.1.z());
        let total_size = slide.shapes.iter().map(|e| e.1.size()).sum();
        let mut refs = vec![Referer::Shape(0); slide.shapes.len()];
        let mut shapes_dyn = Vec::with_capacity(total_size);
        let mut shapes_const = Vec::with_capacity(total_size);
        let mut shapes_groups = Vec::with_capacity(total_size);
        let mut trigger_update = Vec::with_capacity(total_size);
        let mut referer_id = 0;
        let mut text_data = String::new();
        for (id, shape) in slide.shapes.into_iter().rev() {
            let group_size = shape.size();
            let (mut queue, referer) = match shape {
                Shape::Group { mut shapes, .. } => {
                    let referer = Referer::Group(referer_id, group_size);
                    shapes.sort_by_key(|a| Reverse(a.z()));
                    refs[id] = referer;
                    (shapes, referer)
                }
                shape => {
                    let referer = Referer::Shape(referer_id);
                    refs[id] = referer;
                    (vec![shape], referer)
                }
            };
            while let Some(shape) = queue.pop() {
                match shape {
                    Shape::Shape {
                        state: ShapeState { x, y, w, h, color },
                        text,
                        name,
                        ..
                    } => {
                        shapes_dyn.push(ShapeDynState {
                            x,
                            y,
                            w,
                            h,
                            visibility: Visibility::Unknown,
                        });
                        if !text.is_ascii() {
                            return Err("unsupported: non ascii text");
                        }
                        let text_off = if let Some(off) = text_data.find(&text) {
                            off as u16
                        } else {
                            let off = text_data.len() as u16;
                            text_data.write_str(&text).unwrap();
                            off
                        };
                        shapes_const.push(ShapeConstState {
                            color,
                            x,
                            y,
                            text_off,
                            text_len: text.len() as u16,
                        });
                        shapes_groups.push(referer);
                        trigger_update.push(name.contains("UPDATE"));
                        referer_id += 1;
                    }
                    Shape::Group { mut shapes, .. } => {
                        shapes.sort_by_key(|a| Reverse(a.z()));
                        queue = [queue, shapes].concat();
                    }
                }
            }
        }

        let mut main_context = slide.timeline.main_context;
        init_context(&mut main_context, &refs, &mut shapes_dyn, &mut shapes_const);
        let mut contexts = vec![Context::default(); total_size];
        let mut sorted_contexts = slide
            .timeline
            .contexts
            .into_iter()
            .enumerate()
            .collect::<Vec<_>>();
        sorted_contexts.sort_by_key(|c| c.1.prio);
        for (id, mut context) in sorted_contexts {
            init_context(&mut context, &refs, &mut shapes_dyn, &mut shapes_const);
            contexts[refs[id].index()] = context;
        }

        if !trigger_update.iter().any(|x| *x) {
            trigger_update.iter_mut().for_each(|x| *x = true);
        }
        Ok(Self {
            timeline: Timeline {
                prio: 0,
                main_context,
                contexts,
            },
            cache_hit: CacheHit {
                x: 0.,
                y: 0.,
                index: 0,
            },
            cache_data: CacheData {
                update: false,
                start: 0,
                end: shapes_dyn.len() - 1,
            },
            states_dyn: shapes_dyn,
            states_const: shapes_const,
            text_data: text_data.into_bytes(),
            trigger_update,
            referers: shapes_groups,
            original: refs,
            width: slide.width,
            height: slide.height,
            iters: 0,
            h: H::new(total_size),
        })
    }

    fn common_under(&mut self, x: f32, y: f32) -> Option<Referer> {
        for (index, state) in self.states_dyn.iter().enumerate().rev() {
            if state.is_visible() && state.contains(x, y) {
                update_iters!(self.iters, self.states_const.len() - index);
                #[cfg(feature = "print_under")]
                {
                    let s = &self.states_const[index];
                    if s.text_len > 0 {
                        let start = s.text_off as usize;
                        let end = (s.text_off + s.text_len) as usize;
                        println!("{:?}", String::from_utf8_lossy(&self.text_data[start..end]));
                    }
                }
                return Some(self.referers[index]);
            }
        }
        update_iters!(self.iters, self.states_const.len());
        None
    }

    fn common_render<P: PixelStore<Brush = Color>, C: CanvasStore<P>>(
        &self,
        scale: f32,
        background: Color,
    ) -> C {
        let width = (self.width * scale) as usize;
        let height = (self.height * scale) as usize;
        let mut canvas = C::new(width, height, background);
        for i in 0..self.states_dyn.len() {
            let ShapeDynState {
                x,
                y,
                w,
                h,
                visibility: visibiliy,
            } = self.states_dyn[i];
            if visibiliy.is_visible() {
                let ShapeConstState {
                    color,
                    text_off,
                    text_len,
                    ..
                } = self.states_const[i];
                let x = (x * scale + 0.5) as isize;
                let y = (y * scale + 0.5) as isize;
                let w = (w * scale + 0.5) as isize;
                let h = (h * scale + 0.5) as isize;
                let text = (text_len > 0).then_some({
                    let start = text_off as usize;
                    let end = (text_off + text_len) as usize;
                    unsafe { str::from_utf8_unchecked(&self.text_data[start..end]) }
                });
                canvas.fill_rect(x, y, w, h, color, text);
            }
        }
        canvas
    }
}

impl Runner for Presentation<Raw> {
    type Under = Referer;

    fn new_raw(slide: Slide, _x: f32, _y: f32) -> Result<Self, RunnerError> {
        Self::common_new(slide)
    }

    fn render<P: PixelStore<Brush = Color>, C: CanvasStore<P>>(
        &self,
        scale: f32,
        background: Color,
    ) -> C {
        self.common_render(scale, background)
    }

    fn under(&mut self, x: f32, y: f32) -> Option<Referer> {
        self.common_under(x, y)
    }

    fn iters(&self) -> usize {
        self.iters
    }

    fn run(&mut self, target: Option<Referer>) -> ClickResult {
        self.cache_data.update = true;
        self.cache_data.start = 0;
        self.cache_data.end = self.states_dyn.len() - 1;

        let (target, context) = match target {
            Some(referer) => {
                let context = &mut self.timeline.contexts[referer.index()];
                if context.animations.is_empty() {
                    (None, &mut self.timeline.main_context)
                } else {
                    (Some(referer), context)
                }
            }
            None => (None, &mut self.timeline.main_context),
        };

        let head = if context.head == context.animations.len() {
            if target.is_none() {
                return ClickResult::Halt;
            }
            0
        } else {
            context.head
        };
        context.head = context.animations.len();

        let mut first = true;
        for (head, animation) in context.animations.iter_mut().enumerate().skip(head) {
            if !first && animation.click {
                context.head = head;
                break;
            }
            first = false;
            let (start, end) = animation.target.bounds();
            for i in start..end {
                apply_effect(
                    &mut animation.effect,
                    &mut self.states_dyn[i],
                    &self.states_const[i],
                );
            }
        }
        ClickResult::from(target.map(|t| self.trigger_update[t.index()]))
    }
}

impl Runner for Presentation<Cached> {
    type Under = Referer;

    fn new_raw(slide: Slide, _x: f32, _y: f32) -> Result<Self, RunnerError> {
        Self::common_new(slide)
    }

    fn render<P: PixelStore<Brush = Color>, C: CanvasStore<P>>(
        &self,
        scale: f32,
        background: Color,
    ) -> C {
        self.common_render(scale, background)
    }

    fn iters(&self) -> usize {
        self.iters
    }

    fn under(&mut self, x: f32, y: f32) -> Option<Referer> {
        let start_index = if self.cache_hit.x == x && self.cache_hit.y == y {
            self.cache_hit.index + 1
        } else {
            self.states_dyn.len()
        };
        for (index, state) in self.states_dyn[..start_index].iter().enumerate().rev() {
            if state.is_visible() && state.contains(x, y) {
                update_iters!(self.iters, start_index - index);
                self.cache_hit = CacheHit { x, y, index };
                return Some(self.referers[index]);
            }
        }
        update_iters!(self.iters, start_index);
        self.cache_hit = CacheHit { x, y, index: 0 };
        None
    }

    fn run(&mut self, target: Option<Referer>) -> ClickResult {
        let (target, context) = match target {
            Some(referer) => {
                let context = &mut self.timeline.contexts[referer.index()];
                if context.animations.is_empty() {
                    (None, &mut self.timeline.main_context)
                } else {
                    (Some(referer), context)
                }
            }
            None => (None, &mut self.timeline.main_context),
        };

        let head = if context.head == context.animations.len() {
            if target.is_none() {
                return ClickResult::Halt;
            }
            0
        } else {
            context.head
        };
        context.head = context.animations.len();

        let mut cache_index = self.cache_hit.index;
        let (mut cache_min, mut cache_max) = if self.cache_data.update {
            (self.cache_data.start, self.cache_data.end)
        } else {
            (self.states_dyn.len(), 0)
        };

        let mut first = true;
        for (head, animation) in context.animations.iter_mut().enumerate().skip(head) {
            if !first && animation.click {
                context.head = head;
                break;
            }
            first = false;
            let (start, end) = animation.target.bounds();
            for i in start..end {
                let (perceptible, obstructible) = apply_effect(
                    &mut animation.effect,
                    &mut self.states_dyn[i],
                    &self.states_const[i],
                );
                if obstructible
                    && i > cache_index
                    && self.states_dyn[i].contains(self.cache_hit.x, self.cache_hit.y)
                {
                    cache_index = i;
                }
                if perceptible && i < cache_min {
                    cache_min = i;
                }
                if perceptible && i > cache_max {
                    cache_max = i;
                }
            }
        }
        self.cache_hit.index = cache_index;
        self.cache_data.start = cache_min;
        self.cache_data.end = cache_max;
        self.cache_data.update = true;

        ClickResult::from(target.map(|t| self.trigger_update[t.index()]))
    }
}

impl Runner for Presentation<Filtered> {
    type Under = Referer;

    fn new_raw(slide: Slide, x: f32, y: f32) -> Result<Self, RunnerError> {
        let mut p = Self::common_new(slide)?;
        p.update_filter(x, y);
        Ok(p)
    }

    fn render<P: PixelStore<Brush = Color>, C: CanvasStore<P>>(
        &self,
        scale: f32,
        background: Color,
    ) -> C {
        self.common_render(scale, background)
    }

    fn iters(&self) -> usize {
        self.iters
    }

    fn under(&mut self, x: f32, y: f32) -> Option<Referer> {
        if self.cache_hit.x != x || self.cache_hit.y != y {
            return self.common_under(x, y);
        }
        let i = self.h.filter.last();
        update_iters!(
            self.iters,
            (self.states_const.len() - i.unwrap_or(0)) >> CELL_SHIFT
        );
        i.map(|index| self.referers[index])
    }

    fn run(&mut self, target: Option<Referer>) -> ClickResult {
        let (target, context) = match target {
            Some(referer) => {
                let context = &mut self.timeline.contexts[referer.index()];
                if context.animations.is_empty() {
                    (None, &mut self.timeline.main_context)
                } else {
                    (Some(referer), context)
                }
            }
            None => (None, &mut self.timeline.main_context),
        };

        let head = if context.head == context.animations.len() {
            if target.is_none() {
                return ClickResult::Halt;
            }
            0
        } else {
            context.head
        };
        context.head = context.animations.len();

        let (mut cache_min, mut cache_max) = if self.cache_data.update {
            (self.cache_data.start, self.cache_data.end)
        } else {
            (self.states_dyn.len(), 0)
        };

        let mut first = true;
        for (head, animation) in context.animations.iter_mut().enumerate().skip(head) {
            if !first && animation.click {
                context.head = head;
                break;
            }
            first = false;
            let (start, end) = animation.target.bounds();
            for i in start..end {
                let (perceptible, obstructible) = apply_effect(
                    &mut animation.effect,
                    &mut self.states_dyn[i],
                    &self.states_const[i],
                );
                let state = &self.states_dyn[i];
                if obstructible && state.contains(self.cache_hit.x, self.cache_hit.y) {
                    self.h.filter.set(i);
                } else {
                    self.h.filter.unset(i);
                }
                if perceptible && i < cache_min {
                    cache_min = i;
                }
                if perceptible && i > cache_max {
                    cache_max = i;
                }
            }
        }
        self.cache_data.start = cache_min;
        self.cache_data.end = cache_max;
        self.cache_data.update = true;

        ClickResult::from(target.map(|t| self.trigger_update[t.index()]))
    }
}
impl Presentation<Filtered> {
    pub fn update_filter(&mut self, x: f32, y: f32) {
        self.cache_hit.x = x;
        self.cache_hit.y = y;
        for (i, state) in self.states_dyn.iter().enumerate() {
            if state.is_visible() && state.contains(x, y) {
                self.h.filter.set(i);
            } else {
                self.h.filter.unset(i);
            }
        }
    }
}

impl<H: HitTest> Observe for Presentation<H>
where
    Self: Runner<Under = Referer>,
{
    fn is_visible(&self, r: Referer) -> bool {
        self.states_dyn[self.original[r.index()].index()].is_visible()
    }
    fn under_referer(&mut self, x: f32, y: f32) -> Option<Referer> {
        let inner = self.under(x, y)?.index();
        let original = self.original.iter().position(|r| r.index() == inner)?;
        Some(Referer::Shape(original))
    }
}

pub fn apply_effect(
    effect: &mut Effect,
    state_dyn: &mut ShapeDynState,
    state_const: &ShapeConstState,
) -> (bool, bool) {
    let old_visibility = state_dyn.visibility;
    match effect {
        Effect::Path { x, y, .. } => {
            state_dyn.x = state_const.x + *x;
            state_dyn.y = state_const.y + *y;
        }
        Effect::Appear => state_dyn.visibility = Visibility::Visible,
        Effect::Disappear => state_dyn.visibility = Visibility::Hidden,
        Effect::SlideIn { .. } => {
            state_dyn.visibility = Visibility::Visible;
            state_dyn.x = state_const.x;
            state_dyn.y = state_const.y;
        }
        Effect::SlideOut {
            complete, origin, ..
        } => {
            if *complete {
                state_dyn.visibility = Visibility::Hidden;
                state_dyn.x = state_const.x;
                state_dyn.y = state_const.y;
            } else if let Some((x, y)) = *origin {
                state_dyn.x = x;
                state_dyn.y = y;
            } else {
                *origin = Some((state_dyn.x, state_dyn.y));
            }
        }
    }
    match (old_visibility, state_dyn.visibility) {
        (Visibility::Unknown, Visibility::Hidden) | (Visibility::Visible, Visibility::Hidden) => {
            (true, false)
        }
        (_, Visibility::Visible) => (true, true),
        _ => (false, false),
    }
}

pub fn init_effect(
    effect: &mut Effect,
    _states_dyn: &[ShapeDynState],
    states_const: &[ShapeConstState],
) {
    match effect {
        Effect::Path {
            path,
            x,
            y,
            relative,
        } => {
            *path = Vec::new();
            let mut cx = f32::MAX;
            let mut cy = f32::MAX;
            for state in states_const {
                if state.x < cx {
                    cx = state.x;
                }
                if state.y < cy {
                    cy = state.y;
                }
            }
            if !*relative {
                *x -= cx;
                *y -= cy;
            }
        }
        _ => {}
    }
}

pub fn init_context(
    context: &mut Context,
    refs: &[Referer],
    shapes_dyn: &mut [ShapeDynState],
    shapes_const: &mut [ShapeConstState],
) {
    for animation in &mut context.animations {
        let old_index = animation.target.index();
        let target = refs[old_index];
        animation.target = target;
        let (start, end) = target.bounds();
        init_effect(
            &mut animation.effect,
            &shapes_dyn[start..end],
            &shapes_const[start..end],
        );
        for state_dyn in &mut shapes_dyn[start..end] {
            match (animation.effect.preset(), state_dyn.visibility) {
                (Preset::Entr(_, _), Visibility::Unknown) => {
                    state_dyn.visibility = Visibility::Hidden
                }
                (_, Visibility::Unknown) => state_dyn.visibility = Visibility::Visible,
                _ => {}
            }
        }
    }
}
