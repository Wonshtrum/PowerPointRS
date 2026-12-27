use crate::xmlgen::Node;
use crate::{Animation, Area, Color, Context, Direction, Effect, Preset, Referer, Shape, Slide};

pub fn to_emu(x: f32) -> String {
    // EMU / drawingml coordinates are integers.
    format!("{}", (x * 100_000.).round() as i64)
}

struct Ctx {
    /// index 0 doesn't exist
    /// index 1 for the spTree
    /// 2..shapes.len()+2 for the top level shapes
    next_shape_id: usize,
    next_time_id: u32,
    width: f32,
    height: f32,
}

impl From<&Slide> for Ctx {
    fn from(s: &Slide) -> Self {
        Self {
            next_shape_id: s.shapes.len() + 2,
            next_time_id: 1,
            width: s.width,
            height: s.height,
        }
    }
}

impl Ctx {
    fn new(width: f32, height: f32, first_shape_id: usize) -> Self {
        Self {
            next_shape_id: first_shape_id,
            next_time_id: 1,
            width,
            height,
        }
    }

    /// Allocate a fresh drawing-object id (used for shapes/groups that
    /// don't have a reserved, predictable id - i.e. anything nested inside
    /// a group).
    fn new_shape_id(&mut self) -> usize {
        let id = self.next_shape_id;
        self.next_shape_id += 1;
        id
    }

    fn new_time_id(&mut self) -> u32 {
        let id = self.next_time_id;
        self.next_time_id += 1;
        id
    }

    fn frac_x(&self, x: f32) -> f32 {
        if self.width != 0. {
            x / self.width
        } else {
            0.
        }
    }

    fn frac_y(&self, y: f32) -> f32 {
        if self.height != 0. {
            y / self.height
        } else {
            0.
        }
    }
}

//=========================================================
// Shape tree

fn color_hex(c: Color) -> String {
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

fn build_leaf_shape(
    parent: &mut Node,
    id: usize,
    name: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
) {
    let default_name;
    let display_name = if name.is_empty() {
        default_name = format!("Shape {id}");
        &default_name
    } else {
        name
    };

    let sp = parent.open("p:sp", &[]);
    sp.open("p:nvSpPr", &[])
        .open_and_close(
            "p:cNvPr",
            &[("id", &id.to_string()), ("name", display_name)],
        )
        .open_and_close("p:cNvSpPr", &[])
        .open_and_close("p:nvPr", &[]);

    let sp_pr = sp.open("p:spPr", &[]);
    sp_pr
        .open("a:xfrm", &[])
        .open_and_close("a:off", &[("x", &to_emu(x)), ("y", &to_emu(y))])
        .open_and_close("a:ext", &[("cx", &to_emu(w)), ("cy", &to_emu(h))]);
    sp_pr
        .open("a:prstGeom", &[("prst", "rect")])
        .open_and_close("a:avLst", &[]);
    sp_pr
        .open("a:solidFill", &[])
        .open_and_close("a:srgbClr", &[("val", &color_hex(color))]);
}

fn build_shape(ctx: &mut Ctx, parent: &mut Node, id: usize, shape: &Shape) {
    match shape {
        Shape::Shape { name, state, .. } => {
            build_leaf_shape(
                parent,
                id,
                name,
                state.x,
                state.y,
                state.w,
                state.h,
                state.color,
            );
        }
        Shape::Group { name, shapes, .. } => {
            let Area { x, y, w, h } = shape.area();
            let default_name;
            let display_name = if name.is_empty() {
                default_name = format!("Group {id}");
                &default_name
            } else {
                *name
            };

            let grp_sp = parent.open("p:grpSp", &[]);
            grp_sp
                .open("p:nvGrpSpPr", &[])
                .open_and_close(
                    "p:cNvPr",
                    &[("id", &id.to_string()), ("name", display_name)],
                )
                .open_and_close("p:cNvGrpSpPr", &[])
                .open_and_close("p:nvPr", &[]);

            grp_sp
                .open("p:grpSpPr", &[])
                .open("a:xfrm", &[])
                .open_and_close("a:off", &[("x", &to_emu(x)), ("y", &to_emu(y))])
                .open_and_close("a:ext", &[("cx", &to_emu(w)), ("cy", &to_emu(h))])
                .open_and_close("a:chOff", &[("x", &to_emu(x)), ("y", &to_emu(y))])
                .open_and_close("a:chExt", &[("cx", &to_emu(w)), ("cy", &to_emu(h))]);

            let mut children: Vec<&Shape> = shapes.iter().collect();
            children.sort_by_key(|s| s.z());
            for child in children {
                let child_id = ctx.new_shape_id();
                build_shape(ctx, grp_sp, child_id, child);
            }
        }
    }
}

fn build_sp_tree(ctx: &mut Ctx, root: &mut Node, slide: &Slide) {
    let sp_tree = root.open("p:spTree", &[]);
    sp_tree
        .open("p:nvGrpSpPr", &[])
        .open_and_close("p:cNvPr", &[("id", "1"), ("name", "")])
        .open_and_close("p:cNvGrpSpPr", &[])
        .open_and_close("p:nvPr", &[]);

    sp_tree
        .open("p:grpSpPr", &[])
        .open("a:xfrm", &[])
        .open_and_close("a:off", &[("x", "0"), ("y", "0")])
        .open_and_close("a:ext", &[("cx", "0"), ("cy", "0")])
        .open_and_close("a:chOff", &[("x", "0"), ("y", "0")])
        .open_and_close("a:chExt", &[("cx", "0"), ("cy", "0")]);

    let mut ordered: Vec<&(usize, Shape)> = slide.shapes.iter().collect();
    ordered.sort_by_key(|(_, shape)| shape.z());
    for (index, shape) in ordered {
        debug_assert_eq!(slide.shapes[*index].0, *index);
        build_shape(ctx, sp_tree, index + 2, shape);
    }
}

//=========================================================
// Timing

fn preset_attrs(effect: &Effect) -> (&'static str, u8, u8) {
    let (class, id, subtype) = match effect.preset() {
        Preset::Entr(id, sub) => ("entr", id, sub),
        Preset::Emph(id, sub) => ("emph", id, sub),
        Preset::Path(id, sub) => ("path", id, sub),
        Preset::Exit(id, sub) => ("exit", id, sub),
    };
    (class, id, subtype)
}

fn direction_wipe(direction: Direction) -> &'static str {
    match direction {
        Direction::Up => "up",
        Direction::Down => "down",
        Direction::Left => "left",
        Direction::Right => "right",
    }
}

fn build_tgt_el(parent: &mut Node, target: &Referer) {
    parent
        .open("p:tgtEl", &[])
        .open_and_close("p:spTgt", &[("spid", &(target.index() + 2).to_string())]);
}

fn build_bhvr(ctx: &mut Ctx, parent: &mut Node, target: &Referer, attrs: &[&str], delay: u32) {
    let id = ctx.new_time_id();
    let c_bhvr = parent.open("p:cBhvr", &[]);
    let c_tn = c_bhvr.open(
        "p:cTn",
        &[("id", &id.to_string()), ("dur", "1"), ("fill", "hold")],
    );
    if delay > 0 {
        c_tn.open("p:stCondLst", &[])
            .open_and_close("p:cond", &[("delay", &delay.to_string())]);
    }
    build_tgt_el(c_bhvr, target);
    let attr_lst = c_bhvr.open("p:attrNameLst", &[]);
    for attr in attrs {
        attr_lst.open("p:attrName", &[]).text(*attr);
    }
}

fn build_set(
    ctx: &mut Ctx,
    parent: &mut Node,
    target: &Referer,
    attr: &str,
    val: &str,
    delay: u32,
) {
    let set = parent.open("p:set", &[]);
    build_bhvr(ctx, set, target, &[attr], delay);
    set.open("p:to", &[])
        .open_and_close("p:strVal", &[("val", val)]);
}

fn build_behavior(ctx: &mut Ctx, parent: &mut Node, animation: &Animation) {
    let target = &animation.target;
    match &animation.effect {
        Effect::Appear => {
            build_set(ctx, parent, target, "style.visibility", "visible", 0);
        }
        Effect::Disappear => {
            build_set(ctx, parent, target, "style.visibility", "hidden", 0);
        }
        Effect::SlideIn { direction } => {
            // TODO: handle direction
            build_set(ctx, parent, target, "style.visibility", "visible", 0);
            build_set(ctx, parent, target, "ppt_x", "#ppt_x", 0);
            build_set(ctx, parent, target, "ppt_y", "#ppt_y", 0);
        }
        Effect::SlideOut {
            direction,
            complete,
            ..
        } => {
            // TODO: cleanup origin + complete
            build_set(ctx, parent, target, "style.visibility", "visible", 0);
            build_set(ctx, parent, target, "ppt_x", "#ppt_x", 0);
            build_set(ctx, parent, target, "ppt_y", "#ppt_y", 0);
            if !complete {
                panic!("incomplete SlideOut");
            }
        }
        Effect::Path {
            path,
            x,
            y,
            relative,
        } => {
            // TODO: relative
            // "M x y L p0 p1 p2 ..."
            let mut path_str = format!("M {} {}", ctx.frac_x(*x), ctx.frac_y(*y));
            if path.is_empty() {
                path_str.push_str(" l 0 0");
            } else {
                let pts: String = path
                    .iter()
                    .map(|(px, py)| format!(" L {} {}", ctx.frac_x(*px), ctx.frac_y(*py)))
                    .collect();
                path_str.push_str(&pts);
            }
            let anim_motion =
                parent.open("p:animMotion", &[("path", &path_str), ("origin", "layout")]);
            build_bhvr(ctx, anim_motion, target, &["ppt_x", "ppt_y"], 0);
        }
    }
}

fn build_anim_par(ctx: &mut Ctx, animation: &Animation) -> Node {
    let par_id = ctx.new_time_id();
    let (preset_class, preset_id, preset_subtype) = preset_attrs(&animation.effect);
    let node_type = if animation.click {
        "clickEffect"
    } else {
        "withEffect"
    };

    let mut par = Node::new("p:par");
    let c_tn = par.open(
        "p:cTn",
        &[
            ("id", &par_id.to_string()),
            ("presetID", &preset_id.to_string()),
            ("presetClass", preset_class),
            ("presetSubtype", &preset_subtype.to_string()),
            ("fill", "hold"),
            ("nodeType", node_type),
        ],
    );
    c_tn.open("p:stCondLst", &[])
        .open_and_close("p:cond", &[("delay", "0")]);
    let child_tn_lst = c_tn.open("p:childTnLst", &[]);
    build_behavior(ctx, child_tn_lst, animation);
    par
}

fn build_click_groups(ctx: &mut Ctx, animations: &[Animation]) -> Vec<Node> {
    let mut groups: Vec<Node> = Vec::new();
    let mut current: Vec<Node> = Vec::new();

    for animation in animations {
        let par = build_anim_par(ctx, animation);
        if animation.click && !current.is_empty() {
            groups.push(wrap_click_group(ctx, std::mem::take(&mut current)));
        }
        current.push(par);
    }
    if !current.is_empty() {
        groups.push(wrap_click_group(ctx, current));
    }
    groups
}

fn wrap_click_group(ctx: &mut Ctx, items: Vec<Node>) -> Node {
    let group_id = ctx.new_time_id();
    let inner_id = ctx.new_time_id();

    let mut par = Node::new("p:par");
    let c_tn = par.open("p:cTn", &[("id", &group_id.to_string()), ("fill", "hold")]);
    c_tn.open("p:stCondLst", &[])
        .open_and_close("p:cond", &[("delay", "indefinite")]);
    let child = c_tn
        .open("p:childTnLst", &[])
        .open("p:par", &[])
        .open("p:cTn", &[("id", &inner_id.to_string()), ("fill", "hold")]);
    child
        .open("p:stCondLst", &[])
        .open_and_close("p:cond", &[("delay", "0")]);
    let child = child.open("p:childTnLst", &[]);
    for item in items {
        child.append(item);
    }
    par
}

fn build_main_seq(ctx: &mut Ctx, main_context: &Context) -> Node {
    let main_seq_cn_id = ctx.new_time_id();

    let groups = build_click_groups(ctx, &main_context.animations);

    let mut seq = Node::new("p:seq").with_attrs(&[("concurrent", "1"), ("nextAc", "seek")]);
    let c_tn = seq.open(
        "p:cTn",
        &[
            ("id", &main_seq_cn_id.to_string()),
            ("dur", "indefinite"),
            ("nodeType", "mainSeq"),
        ],
    );
    let child_tn_lst = c_tn.open("p:childTnLst", &[]);
    if groups.is_empty() {
        let group_id = ctx.new_time_id();
        child_tn_lst
            .open("p:par", &[])
            .open_and_close("p:cTn", &[("id", &group_id.to_string())]);
    }
    for group in groups {
        child_tn_lst.append(group);
    }
    seq.open("p:prevCondLst", &[])
        .open("p:cond", &[("evt", "onPrev"), ("delay", "0")])
        .open("p:tgtEl", &[])
        .open_and_close("p:sldTgt", &[]);
    seq.open("p:nextCondLst", &[])
        .open("p:cond", &[("evt", "onNext"), ("delay", "0")])
        .open("p:tgtEl", &[])
        .open_and_close("p:sldTgt", &[]);

    seq
}

fn build_trigger_seq(ctx: &mut Ctx, sub_context: &Context, trigger_shape_id: usize) -> Node {
    let cn_id = ctx.new_time_id();

    let groups = build_click_groups(ctx, &sub_context.animations);

    let mut seq = Node::new("p:seq").with_attrs(&[("concurrent", "1"), ("nextAc", "seek")]);
    let c_tn = seq.open(
        "p:cTn",
        &[
            ("id", &cn_id.to_string()),
            ("nodeType", "interactiveSeq"),
            ("restart", "whenNotActive"),
            ("fill", "hold"),
            ("evtFilter", "cancelBubble"),
        ],
    );
    c_tn.open("p:stCondLst", &[])
        .open("p:cond", &[("evt", "onClick"), ("delay", "0")])
        .open("p:tgtEl", &[])
        .open_and_close("p:spTgt", &[("spid", &trigger_shape_id.to_string())]);
    c_tn.open("p:endSync", &[("delay", "0"), ("evt", "end")])
        .open_and_close("p:rtn", &[("val", "all")]);
    let child_tn_lst = c_tn.open("p:childTnLst", &[]);
    for group in groups {
        child_tn_lst.append(group);
    }
    seq.open("p:nextCondLst", &[])
        .open("p:cond", &[("evt", "onClick"), ("delay", "0")])
        .open("p:tgtEl", &[])
        .open_and_close("p:spTgt", &[("spid", &trigger_shape_id.to_string())]);
    seq
}

// TODO: cleanup head
fn build_timing(ctx: &mut Ctx, root: &mut Node, slide: &Slide) {
    let root_id = ctx.new_time_id();

    let main_seq = build_main_seq(ctx, &slide.timeline.main_context);

    let trigger_seqs: Vec<Node> = slide
        .timeline
        .contexts
        .iter()
        .enumerate()
        .filter(|(_, sub_context)| !sub_context.animations.is_empty())
        .map(|(index, sub_context)| build_trigger_seq(ctx, sub_context, index + 2))
        .collect();

    let child_tn_lst = root
        .open("p:timing", &[])
        .open("p:tnLst", &[])
        .open("p:par", &[])
        .open(
            "p:cTn",
            &[
                ("id", &root_id.to_string()),
                ("dur", "indefinite"),
                ("restart", "never"),
                ("nodeType", "tmRoot"),
            ],
        )
        .open("p:childTnLst", &[]);
    child_tn_lst.append(main_seq);
    for seq in trigger_seqs {
        child_tn_lst.append(seq);
    }
}

//=========================================================
// Slide

impl Slide {
    pub fn to_slide_xml(&self) -> String {
        let mut sld = Node::new("p:sld").with_attrs(&[
            (
                "xmlns:a",
                "http://schemas.openxmlformats.org/drawingml/2006/main",
            ),
            (
                "xmlns:r",
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
            ),
            (
                "xmlns:p",
                "http://schemas.openxmlformats.org/presentationml/2006/main",
            ),
        ]);

        let mut ctx = Ctx::from(self);

        let c_sld = sld.open("p:cSld", &[]);
        build_sp_tree(&mut ctx, c_sld, self);
        build_timing(&mut ctx, &mut sld, self);

        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{}",
            sld.to_string_pretty()
        )
    }
}
