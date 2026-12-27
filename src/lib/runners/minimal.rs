use std::{collections::HashMap, fmt};

use crate::{
    filters::{Cell, DoubleFilter, Filter, CELL_MASK, CELL_SHIFT},
    render::{CanvasStore, PixelStore},
    runners::{update_iters, ClickResult, Runner, RunnerError},
    scenario::Observe,
    Color, Context, Effect, Referer, Shape, ShapeState, Slide,
};

#[derive(Clone)]
pub struct ShapeConstState {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: Color,
    pub hide: bool,
    pub text: String,
}

#[derive(Clone, Default)]
pub struct CellOp {
    pub set: Cell,
    pub unset: Cell,
}

impl std::fmt::Debug for CellOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CellOp")
            .field("set", &format!("{:064b}", self.set))
            .field("unset", &format!("{:064b}", self.unset))
            .finish()
    }
}

impl CellOp {
    pub fn set(&mut self, val: Cell) {
        self.set |= val;
        self.unset &= !val;
    }
    pub fn unset(&mut self, val: Cell) {
        self.set &= !val;
        self.unset |= val;
    }
}

#[derive(Clone, Debug)]
pub struct MinAnimation {
    pub cell: usize,
    pub visibility: CellOp,
    pub targeting: CellOp,
}

#[derive(Clone, Default, Debug)]
pub struct MinContext {
    pub head: usize,
    pub animations: Vec<Vec<MinAnimation>>,
}

#[derive(Clone, Default, Debug)]
pub struct MinTimeline {
    pub main_context: MinContext,
    pub contexts: Vec<MinContext>,
}

pub struct Presentation {
    pub states_const: Vec<ShapeConstState>,
    pub states_dyn: DoubleFilter,
    pub trigger_update: Filter,
    pub timeline: MinTimeline,
    pub target: (f32, f32),
    /// referer of the original slide -> index in this runner
    pub original: Vec<usize>,
    pub width: f32,
    pub height: f32,
    pub iters: usize,
}

impl fmt::Debug for Presentation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for state_const in &self.states_const {
            f.write_fmt(format_args!(
                "| {:04} {:04} {:04} {:04} ",
                state_const.x, state_const.y, state_const.w, state_const.h
            ))?;
        }
        for i in 0..self.states_const.len() {
            let (visible, targeted) = self.states_dyn.get(i);
            f.write_fmt(format_args!("| {visible:05} {targeted:05}         ",))?;
        }
        f.write_str("|\n")?;
        Ok(())
    }
}

impl Runner for Presentation {
    type Under = usize;

    fn new_raw(mut slide: Slide, x: f32, y: f32) -> Result<Self, RunnerError> {
        let target = (x, y);
        slide.shapes.sort_by_key(|s| s.1.z());
        let total_size = slide.shapes.iter().map(|e| e.1.size()).sum();
        let mut refs = vec![0; slide.shapes.len()];
        let mut trigger_update = Filter::new(total_size);
        let mut shapes_dyn = DoubleFilter::new(total_size);
        let mut shapes_const = Vec::with_capacity(total_size);
        for (referer_id, (id, shape)) in slide.shapes.into_iter().rev().enumerate() {
            match shape {
                Shape::Shape {
                    state: ShapeState { x, y, w, h, color },
                    name,
                    text,
                    ..
                } => {
                    refs[id] = referer_id;
                    trigger_update.write(referer_id, name.contains("UPDATE"));
                    shapes_dyn.set(referer_id, Some(true), Some(target == (x, y)));
                    shapes_const.push(ShapeConstState {
                        color,
                        x,
                        y,
                        w,
                        h,
                        text,
                        hide: name.contains("HIDE"),
                    });
                }
                Shape::Group { .. } => return Err("unsupported: groups"),
            };
        }

        let mut firsts = vec![true; total_size];
        let mut main_context = slide.timeline.main_context;
        let main_context = init_context(
            &mut main_context,
            &refs,
            &mut firsts,
            &mut shapes_dyn,
            &mut shapes_const,
            target,
        )?;
        let mut contexts = vec![MinContext::default(); total_size];
        let mut sorted_contexts = slide
            .timeline
            .contexts
            .into_iter()
            .enumerate()
            .collect::<Vec<_>>();
        sorted_contexts.sort_by_key(|c| c.1.prio);
        for (id, mut context) in sorted_contexts {
            contexts[refs[id]] = init_context(
                &mut context,
                &refs,
                &mut firsts,
                &mut shapes_dyn,
                &mut shapes_const,
                target,
            )?;
        }

        Ok(Presentation {
            timeline: MinTimeline {
                main_context,
                contexts,
            },
            trigger_update,
            states_dyn: shapes_dyn,
            states_const: shapes_const,
            width: slide.width,
            height: slide.height,
            iters: 0,
            target,
            original: refs,
        })
    }

    fn under(&mut self, x: f32, y: f32) -> Option<usize> {
        if self.target == (x, y) {
            let i = self.states_dyn.last();
            update_iters!(
                self.iters,
                (self.states_const.len() - i.unwrap_or(0)) >> CELL_SHIFT
            );
            return i;
        } else {
            for i in (0..self.states_const.len()).rev() {
                let (visible, targeted) = self.states_dyn.get(i);
                let state_const = &self.states_const[i];
                if visible {
                    let (sx, sy) = if targeted {
                        self.target
                    } else {
                        (state_const.x, state_const.y)
                    };
                    if x >= sx && y >= sy && x < sx + state_const.w && y < sy + state_const.h {
                        update_iters!(self.iters, self.states_const.len() - i);
                        return Some(i);
                    }
                }
            }
        }
        update_iters!(self.iters, self.states_const.len());
        None
    }

    fn run(&mut self, target: Option<usize>) -> ClickResult {
        let (target, context) = match target {
            Some(referer) => {
                let context = &mut self.timeline.contexts[referer];
                if context.animations.is_empty() {
                    (None, &mut self.timeline.main_context)
                } else {
                    (Some(referer), context)
                }
            }
            None => (None, &mut self.timeline.main_context),
        };
        context.head = if context.head == context.animations.len() {
            if target.is_none() {
                return ClickResult::Halt;
            }
            1
        } else {
            context.head + 1
        };
        for animation in &context.animations[context.head - 1] {
            let cell = &mut self.states_dyn.cells[animation.cell];
            cell.0 |= animation.visibility.set;
            cell.0 &= !animation.visibility.unset;
            cell.1 |= animation.targeting.set;
            cell.1 &= !animation.targeting.unset;
        }
        ClickResult::from(target.map(|t| self.trigger_update.get(t)))
    }

    fn render<P: PixelStore<Brush = Color>, C: CanvasStore<P>>(
        &self,
        scale: f32,
        background: Color,
    ) -> C {
        let width = (self.width * scale) as usize;
        let height = (self.height * scale) as usize;
        let mut canvas = C::new(width, height, background);
        for i in 0..self.states_const.len() {
            let (visible, targeted) = self.states_dyn.get(i);
            if visible {
                let ShapeConstState {
                    color,
                    x,
                    y,
                    w,
                    h,
                    hide,
                    text,
                } = &self.states_const[i];
                if *hide {
                    continue;
                }
                let (x, y) = if targeted { self.target } else { (*x, *y) };
                let x = (x * scale + 0.5) as isize;
                let y = (y * scale + 0.5) as isize;
                let w = (w * scale + 0.5) as isize;
                let h = (h * scale + 0.5) as isize;
                canvas.fill_rect(x, y, w, h, *color, Some(text));
            }
        }
        canvas
    }

    fn iters(&self) -> usize {
        self.iters
    }
}

impl Observe for Presentation {
    fn is_visible(&self, r: Referer) -> bool {
        self.states_dyn.get(self.original[r.index()]).0
    }
    fn under_referer(&mut self, x: f32, y: f32) -> Option<Referer> {
        let inner = self.under(x, y)?;
        let original = self.original.iter().position(|&i| i == inner)?;
        Some(Referer::Shape(original))
    }
}

pub fn init_context(
    context: &mut Context,
    refs: &[usize],
    firsts: &mut [bool],
    shapes_dyn: &mut DoubleFilter,
    shapes_const: &mut [ShapeConstState],
    target_xy: (f32, f32),
) -> Result<MinContext, RunnerError> {
    let mut animations = vec![];
    let mut cells = HashMap::new();
    for animation in context.animations.iter_mut() {
        if animation.click {
            let sequence = cells.into_values().collect::<Vec<_>>();
            cells = HashMap::new();
            animations.push(sequence);
        }
        let old_index = animation.target.index();
        let target = refs[old_index];
        let index = target >> CELL_SHIFT;
        let sub_index = 1 << (target & CELL_MASK);
        let effect = cells.entry(index).or_insert(MinAnimation {
            cell: index,
            visibility: CellOp::default(),
            targeting: CellOp::default(),
        });
        let (ox, oy) = (shapes_const[target].x, shapes_const[target].y);
        match &animation.effect {
            Effect::Appear => {
                effect.visibility.set(sub_index);
            }
            Effect::Disappear => {
                effect.visibility.unset(sub_index);
            }
            Effect::SlideIn { .. } => {
                effect.visibility.set(sub_index);
                if target_xy == (ox, oy) {
                    effect.targeting.set(sub_index);
                } else {
                    effect.targeting.unset(sub_index);
                }
            }
            Effect::SlideOut { complete, .. } => {
                if !*complete {
                    return Err("unsupported: incomplete slideout");
                }
                effect.visibility.unset(sub_index);
                effect.targeting.unset(sub_index);
            }
            Effect::Path { x, y, relative, .. } => {
                let (x, y) = if *relative {
                    (ox + x, oy + y)
                } else {
                    (*x, *y)
                };
                if target_xy == (x, y) {
                    effect.targeting.set(sub_index);
                } else {
                    effect.targeting.unset(sub_index);
                }
            }
        }
        if firsts[target] && animation.effect.is_entr() {
            shapes_dyn.set(target, Some(false), None);
        }
        firsts[target] = false;
    }
    let sequence = cells.into_values().collect::<Vec<_>>();
    if !sequence.is_empty() {
        animations.push(sequence);
    }
    Ok(MinContext {
        head: 0,
        animations,
    })
}
