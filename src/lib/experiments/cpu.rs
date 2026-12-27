use crate::{
    anim,
    scenario::{Case, Input, Scenario},
    shape, Area, Referer, Slide, Z,
};

//=========================================================
// Constants

const D: isize = 4;
const N_BITS: usize = 8;
const N_REGS: usize = 3;

const TX: f32 = 0.;
const TY: f32 = 10.;

const W: f32 = 2.;
const OX: f32 = 10.;
const OY: f32 = 10.;

//=========================================================
// Helpers

fn zz(a: isize, b: isize, c: isize) -> Z {
    let base = a * D + b;
    Z(base, if base >= 0 { c } else { -c }, 0)
}

fn g(x: usize) -> u8 {
    (256. * (x as f64 / 256.).powf(0.5)) as u8
}

fn grey(x: usize) -> (u8, u8, u8) {
    (g(x), g(x), g(x))
}

fn target(s: &mut Slide, t: Referer, on: Referer) {
    anim!(@s, t => Target(TX, TY), on=on);
}
fn place(s: &mut Slide, t: Referer, on: Referer) {
    anim!(@s, t => Place, on=on);
}
fn appear(s: &mut Slide, t: Referer, on: Referer) {
    anim!(@s, t => Appear, on=on);
}
fn appear_click(s: &mut Slide, t: Referer, on: Referer) {
    anim!(@s, t => Appear, c=true, on=on);
}
fn disappear(s: &mut Slide, t: Referer, on: Referer) {
    anim!(@s, t => Disappear, on=on);
}
fn slide_in(s: &mut Slide, t: Referer, on: Referer) {
    anim!(@s, t => SlideIn, on=on);
}
fn slide_out(s: &mut Slide, t: Referer, on: Referer) {
    anim!(@s, t => SlideOut, on=on);
}

//=========================================================
// Gates

struct Gate {
    name: &'static str,
    step: Referer,
}

impl Gate {
    fn call(&self, s: &mut Slide, gate_reset: Referer, ins: Referer, wait: bool) {
        target(s, gate_reset, ins);
        target(s, self.step, ins);
        if wait {
            disappear(s, gate_reset, ins);
            disappear(s, self.step, ins);
        }
    }
}

fn gate1(name: &str, a: u8) -> u8 {
    match name {
        "id" => a,
        "not" => (a == 0) as u8,
        _ => unimplemented!(),
    }
}

fn gate2(name: &str, a: u8, b: u8) -> u8 {
    match name {
        "or" => a | b,
        "xor" => a ^ b,
        "and" => a & b,
        _ => unimplemented!(),
    }
}

fn gate3(name: &str, a: u8, b: u8, c: u8) -> (u8, u8) {
    match name {
        "add" => (a ^ b ^ c, a & b | c & (a | b)),
        "sub" => {
            let na = (a == 0) as u8;
            (a ^ b ^ c, na & b | c & (na | b))
        }
        "rsb" => {
            let (b, a) = (a, b);
            let na = (a == 0) as u8;
            (a ^ b ^ c, na & b | c & (na | b))
        }
        _ => unimplemented!(),
    }
}

//=========================================================
// Byte (registers and memory cells)

/// Shapes shared by every byte
struct ByteCtx {
    set_0: Referer,
    set_1: Referer,
    sh_i: Referer,
    sh_j: Referer,
    ip_reset: Referer,
    d_reset: Referer,
    j_reset: Referer,
    target_imm: Referer,
    target_ld: Referer,
    target_st: Referer,
    target_ls: Referer,
    target_ip: Referer,
    opc: [Referer; N_BITS],
    ptr: [Referer; N_BITS],
    rip: [Referer; N_BITS],
}

struct Byte {
    ip: Option<Referer>,
    target_d: Referer,
    target_i: Option<Referer>,
    target_j: Option<Referer>,
    /// (bit_i, bit_j, set_0, set_1)
    bits: [(Option<Referer>, Option<Referer>, Referer, Referer); N_BITS],
}

impl Byte {
    #[allow(clippy::too_many_arguments)]
    fn new(
        s: &mut Slide,
        c: &ByteCtx,
        x: f32,
        y: f32,
        w: f32,
        is_i: bool,
        is_j: bool,
        addr: Option<usize>,
        reg: Option<usize>,
    ) -> Self {
        let w2 = w / 2.;
        let mut x = x;
        let mut y = y;
        let nb = N_BITS as f32;

        let mut ip = None;
        let mut target_ip = None;
        if addr.is_some() {
            // let addr = s.add(Shape::Group {
            //     z: zz(N_BITS as isize + 1, 0, 0),
            //     shapes: vec![
            //         shape!(TX, TY, 4. * w, 2. * w, c = (240, 200, 0), n = "UPDATE"),
            //         shape!(x, y, 3. * w, w * nb + w, c = (255, 250, 120), n = "UPDATE"),
            //     ],
            // });
            let addr = shape!(@s, TX, TY, 4.*w, 2.*w, Z=zz(N_BITS as isize+1, 0, 0), c=(240, 200, 0), n="UPDATE");
            let t_ip = shape!(@s, x, y, w2, w, c=(240, 200, 0));
            slide_in(s, t_ip, c.ip_reset);
            disappear(s, addr, c.target_ip);
            appear(s, addr, t_ip);
            ip = Some(addr);
            target_ip = Some(t_ip);
        }
        let _bg =
            shape!(@s, x, y, 3.*w, w*nb+w, Z=zz(N_BITS as isize + 1, 0, 0), c=(230, 230, 255));
        x += w2;
        let reset = shape!(@s, x+w, y, w2, w2, Z=zz(N_BITS as isize, 0, 0), c=(200, 0, 200));
        place(s, reset, reset);
        let target_d = shape!(@s, x+w+w2, y, w2, w2, Z=zz(0, 1, 0), c=(255, 0, 255));
        place(s, target_d, target_d);

        let mut target_i = None;
        if is_i {
            let t_i = shape!(@s, x, y, w2, w2, Z=zz(0, 1, 0), c=(0, 0, 200));
            target(s, reset, t_i);
            place(s, t_i, t_i);
            if reg.is_some() {
                appear(s, t_i, c.target_imm);
                appear(s, target_d, c.target_imm);
            }
            target_i = Some(t_i);
        }
        let mut target_j = None;
        if is_j {
            let t_j = shape!(@s, x+w2, y, w2, w2, Z=zz(0, 1, 0), c=(0, 0, 255));
            target(s, reset, t_j);
            place(s, t_j, t_j);
            if let Some(addr) = addr {
                let t_ip = target_ip.unwrap();
                for i in 0..N_BITS {
                    if (1 << i) & addr == 0 {
                        disappear(s, target_d, c.ptr[i]);
                        disappear(s, t_j, c.ptr[i]);
                        disappear(s, t_ip, c.rip[i]);
                    }
                }
                target(s, c.ip_reset, t_ip);
                slide_in(s, target_d, c.d_reset);
                slide_in(s, t_j, c.j_reset);
                target(s, target_d, c.target_st);
                target(s, t_j, c.target_ld);
                target(s, target_d, c.target_ls);
                target(s, t_j, c.target_ls);
                target(s, t_ip, c.target_ip);
            }
            target(s, c.d_reset, target_d);
            target(s, c.j_reset, t_j);
            if reg.is_some() {
                appear(s, t_j, c.target_imm);
            }
            target_j = Some(t_j);
        }

        y += w2;
        let mut bits = [(None, None, reset, reset); N_BITS];
        for i in 0..N_BITS {
            let fi = i as f32;
            let zi = i as isize;
            let set_0 = shape!(@s, x+2.*w2, y+fi*w, w2, w, Z=zz(zi, 2, 0), c=(255, 0, 0));
            let set_1 = shape!(@s, x+3.*w2, y+fi*w, w2, w, Z=zz(zi, 2, 1), c=(0, 255, 0));
            appear(s, set_0, c.set_0);
            disappear(s, set_0, c.set_1);
            target(s, set_0, target_d);
            target(s, set_1, target_d);
            place(s, set_0, set_1);
            place(s, set_1, set_1);
            place(s, set_0, set_0);
            place(s, set_1, set_0);
            let mut bit_i = None;
            let mut bit_j = None;
            if is_i {
                let b = shape!(@s, x, y+fi*w, w2, w, Z=zz(zi, 0, 0), c=grey(i * 10));
                slide_in(s, b, set_1);
                disappear(s, c.sh_i, b);
                target(s, b, target_i.unwrap());
                bit_i = Some(b);
            }
            if is_j {
                let b = shape!(@s, x+w2, y+fi*w, w2, w, Z=zz(zi, 0, 1), c=grey(i * 10 + 20));
                slide_in(s, b, set_1);
                disappear(s, c.sh_j, b);
                target(s, b, target_j.unwrap());
                appear(s, c.rip[i], b);
                if addr.is_some() {
                    appear(s, c.opc[i], b);
                }
                appear(s, c.ptr[i], b);
                bit_j = Some(b);
            }
            for bit in [bit_i, bit_j].into_iter().flatten() {
                place(s, bit, bit);
                place(s, bit, reset);
                disappear(s, bit, set_0);
            }
            s.tl_move(reset);
            if is_i {
                s.tl_move(target_i.unwrap());
            }
            if is_j {
                s.tl_move(target_j.unwrap());
            }
            bits[i] = (bit_i, bit_j, set_0, set_1);
        }

        Byte {
            ip,
            target_d,
            target_i,
            target_j,
            bits,
        }
    }

    fn is_dest(&self, s: &mut Slide, ins: Referer, wait: bool) {
        target(s, self.target_d, ins);
        if wait {
            disappear(s, self.target_d, ins);
        }
    }
    fn is_src_i(&self, s: &mut Slide, ins: Referer, wait: bool) {
        let t = self.target_i.unwrap();
        target(s, t, ins);
        if wait {
            disappear(s, t, ins);
        }
    }
    fn is_src_j(&self, s: &mut Slide, ins: Referer, wait: bool) {
        let t = self.target_j.unwrap();
        target(s, t, ins);
        if wait {
            disappear(s, t, ins);
        }
    }
}

//=========================================================
// Instruction set

struct Isa {
    count: usize,
    ox: f32,
    oy: f32,
    gate_reset: Referer,
    op_reset: Referer,
    d_reset: Referer,
    ip_reset: Referer,
    target_opc: Referer,
    target_imm: Referer,
    target_ld: Referer,
    target_st: Referer,
    target_ls: Referer,
    target_ip: Referer,
    opc: [Referer; N_BITS],
    /// (bit_i, bit_j) of register A
    a_bits: [(Referer, Referer); N_BITS],
    k: Referer,
    zf: Referer,
    key: Referer,
    bcc: Referer,
    bcs: Referer,
    beq: Referer,
    bne: Referer,
}

impl Isa {
    fn instruction(&mut self, s: &mut Slide, name: &str) -> Referer {
        let i = self.count;
        let x = (i / 8) as f32;
        let y = (i % 8) as f32;
        let ins = shape!(@s, self.ox+3.5*x*W, self.oy+y*W, 3.25*W, W, Z=zz(N_BITS as isize, 0, 0), c=(0, 0, 0), t=name);
        let key = shape!(@s, self.ox+3.5*x*W, self.oy+y*W, 3.25*W, W, c=(255, 0, 0), t=name);
        target(s, self.op_reset, ins);
        slide_in(s, ins, self.op_reset);
        target(s, ins, self.target_opc);
        for j in 0..N_BITS {
            let (bit_i, bit_j) = self.a_bits[j];
            if i & (1 << j) == 0 {
                disappear(s, ins, self.opc[j]);
                disappear(s, bit_i, key);
                disappear(s, bit_j, key);
            } else {
                appear(s, bit_i, key);
                appear(s, bit_j, key);
            }
        }
        appear(s, self.k, key);
        appear(s, self.zf, key);
        place(s, self.key, key);
        self.count += 1;
        ins
    }

    fn set_carry(&self, s: &mut Slide, ins: Referer, force: bool) {
        if force {
            disappear(s, self.k, ins);
        }
    }
    fn clr_carry(&self, s: &mut Slide, ins: Referer) {
        appear(s, self.k, ins);
    }
    fn immediate(&self, s: &mut Slide, ins: Referer, wait: bool) {
        disappear(s, self.target_opc, ins);
        if wait {
            slide_in(s, self.target_imm, ins);
        } else {
            appear(s, self.target_imm, ins);
        }
    }
    fn load(&self, s: &mut Slide, ins: Referer, wait: bool) {
        disappear(s, self.target_opc, ins);
        if wait {
            slide_in(s, self.target_ld, ins);
        } else {
            target(s, self.d_reset, ins);
            appear(s, self.target_ld, ins);
        }
    }
    fn store(&self, s: &mut Slide, ins: Referer, wait: bool) {
        disappear(s, self.target_opc, ins);
        if wait {
            slide_in(s, self.target_st, ins);
        } else {
            target(s, self.d_reset, ins);
            appear(s, self.target_st, ins);
        }
    }
    fn load_store(&self, s: &mut Slide, ins: Referer, wait: bool) {
        disappear(s, self.target_opc, ins);
        if wait {
            slide_in(s, self.target_ls, ins);
        } else {
            target(s, self.d_reset, ins);
            appear(s, self.target_ls, ins);
        }
    }
    fn jump(&self, s: &mut Slide, ins: Referer, wait: bool) {
        disappear(s, self.target_opc, ins);
        if wait {
            slide_in(s, self.target_ip, ins);
        } else {
            target(s, self.ip_reset, ins);
            appear(s, self.target_ip, ins);
        }
    }
    fn branch(&self, s: &mut Slide, ins: Referer, b: Referer, f: Referer, v: bool) {
        if v {
            disappear(s, b, ins);
        }
        target(s, b, ins);
        target(s, f, ins);
    }

    fn build(
        &mut self,
        s: &mut Slide,
        regs: &[Byte; N_REGS],
        g1: &[Gate],
        g2: &[Gate],
        g3: &[Gate],
    ) {
        let reg_x = &regs[0];
        let reg_y = &regs[1];
        let reg_a = &regs[2];
        let regs_xy = [(reg_x, "X"), (reg_y, "Y")];
        let regs_xya = [(reg_x, "X"), (reg_y, "Y"), (reg_a, "A")];
        let gr = self.gate_reset;

        for gate in g2.iter().chain(g3.iter()) {
            self.instruction(s, "");
            self.instruction(s, "");
            for (reg, reg_name) in regs_xy {
                let ins = self.instruction(s, &format!("{} {}", gate.name, reg_name));
                reg_a.is_dest(s, ins, false);
                reg_a.is_src_i(s, ins, false);
                reg.is_src_j(s, ins, false);
                gate.call(s, gr, ins, false);
            }
            let ins = self.instruction(s, &format!("{} #", gate.name));
            reg_a.is_dest(s, ins, true);
            reg_a.is_src_i(s, ins, true);
            self.immediate(s, ins, true);
            gate.call(s, gr, ins, true);
            let ins = self.instruction(s, &format!("{} ?", gate.name));
            reg_a.is_dest(s, ins, true);
            reg_a.is_src_i(s, ins, true);
            self.load(s, ins, true);
            gate.call(s, gr, ins, true);
            for (reg, reg_name) in regs_xy {
                let ins = self.instruction(s, &format!("{} ?{}", gate.name, reg_name));
                reg_a.is_dest(s, ins, true);
                reg_a.is_src_i(s, ins, true);
                reg.is_src_j(s, ins, false);
                self.load(s, ins, false);
                gate.call(s, gr, ins, true);
            }
        }

        for (gate, op_name, carry) in [
            (&g1[1], "not", false),
            (&g3[0], "inc", true),
            (&g3[2], "dec", true),
        ] {
            self.instruction(s, "");
            self.instruction(s, "");
            for (reg, reg_name) in regs_xya {
                let ins = self.instruction(s, &format!("{} {}", op_name, reg_name));
                reg.is_dest(s, ins, false);
                reg.is_src_j(s, ins, false);
                self.immediate(s, ins, false);
                self.set_carry(s, ins, carry);
                gate.call(s, gr, ins, false);
            }
            let ins = self.instruction(s, &format!("{} ?", op_name));
            self.load_store(s, ins, true);
            self.set_carry(s, ins, carry);
            gate.call(s, gr, ins, true);
            for (reg, reg_name) in regs_xy {
                let ins = self.instruction(s, &format!("{} ?{}", op_name, reg_name));
                reg.is_src_j(s, ins, false);
                self.load_store(s, ins, false);
                gate.call(s, gr, ins, true);
                self.set_carry(s, ins, carry);
            }
        }

        let mv = &g1[0];
        let cmp = &g3[2];
        let test = &g2[2];
        let ins = self.instruction(s, "KEY");
        target(s, self.key, ins);
        self.instruction(s, "");
        for (si, (src, src_name)) in regs_xya.into_iter().enumerate() {
            for (di, (dst, dst_name)) in regs_xya.into_iter().enumerate() {
                if si == di {
                    continue;
                }
                let ins = self.instruction(s, &format!("T{}{}", src_name, dst_name));
                dst.is_dest(s, ins, false);
                src.is_src_j(s, ins, false);
                mv.call(s, gr, ins, false);
            }
        }

        let ins = self.instruction(s, "CLC");
        self.clr_carry(s, ins);
        let ins = self.instruction(s, "SEC");
        self.set_carry(s, ins, true);
        for (i1, (r1, r1_name)) in regs_xya.into_iter().enumerate() {
            for (i2, (r2, r2_name)) in regs_xya.into_iter().enumerate() {
                if i1 == i2 {
                    continue;
                }
                let ins = self.instruction(s, &format!("CP{}{}", r1_name, r2_name));
                r1.is_src_i(s, ins, false);
                r2.is_src_j(s, ins, false);
                self.clr_carry(s, ins);
                cmp.call(s, gr, ins, false);
            }
        }

        for (reg, reg_name) in regs_xya {
            let ins = self.instruction(s, &format!("CP{} #", reg_name));
            reg.is_src_i(s, ins, true);
            self.immediate(s, ins, true);
            self.clr_carry(s, ins);
            cmp.call(s, gr, ins, true);
        }
        for (reg, reg_name) in regs_xya {
            let ins = self.instruction(s, &format!("CP{} ?", reg_name));
            reg.is_src_i(s, ins, true);
            self.load(s, ins, true);
            self.clr_carry(s, ins);
            cmp.call(s, gr, ins, true);
        }
        for (reg, reg_name) in regs_xy {
            let ins = self.instruction(s, &format!("CPA ?{}", reg_name));
            reg_a.is_src_i(s, ins, true);
            reg.is_src_j(s, ins, false);
            self.load(s, ins, false);
            cmp.call(s, gr, ins, true);
        }

        for (reg, reg_name) in regs_xya {
            let ins = self.instruction(s, &format!("test {}", reg_name));
            reg.is_src_i(s, ins, false);
            reg.is_src_j(s, ins, false);
            self.clr_carry(s, ins);
            test.call(s, gr, ins, false);
        }

        for (reg, reg_name) in regs_xya {
            let ins = self.instruction(s, &format!("ST{} ?", reg_name));
            reg.is_src_j(s, ins, true);
            self.store(s, ins, true);
            mv.call(s, gr, ins, true);
        }
        for (reg, reg_name) in regs_xy {
            let ins = self.instruction(s, &format!("STA ?{}", reg_name));
            reg_a.is_src_j(s, ins, true);
            reg.is_src_j(s, ins, false);
            self.store(s, ins, false);
            mv.call(s, gr, ins, true);
        }

        for (reg, reg_name) in regs_xya {
            let ins = self.instruction(s, &format!("LD{} #", reg_name));
            reg.is_dest(s, ins, true);
            self.immediate(s, ins, true);
            mv.call(s, gr, ins, true);
        }
        for (reg, reg_name) in regs_xya {
            let ins = self.instruction(s, &format!("LD{} ?", reg_name));
            reg.is_dest(s, ins, true);
            self.load(s, ins, true);
            mv.call(s, gr, ins, true);
        }
        for (reg, reg_name) in regs_xy {
            let ins = self.instruction(s, &format!("LDA ?{}", reg_name));
            reg_a.is_dest(s, ins, true);
            reg.is_src_j(s, ins, false);
            self.load(s, ins, false);
            mv.call(s, gr, ins, true);
        }

        let ins = self.instruction(s, "JMP");
        self.jump(s, ins, true);
        for (reg, reg_name) in regs_xya {
            let ins = self.instruction(s, &format!("JP{}", reg_name));
            reg.is_src_j(s, ins, false);
            self.jump(s, ins, false);
        }
        for (name, b, f, v) in [
            ("BCC", self.bcc, self.k, false),
            ("BCS", self.bcs, self.k, true),
            ("BEQ", self.beq, self.zf, false),
            ("BNE", self.bne, self.zf, true),
        ] {
            let ins = self.instruction(s, name);
            self.branch(s, ins, b, f, v);
            self.jump(s, ins, true);
        }

        let (ox, oy) = (self.ox, self.oy);
        let backspace = shape!(@s, ox, oy+8.*W, 3.25*W, W, c=(255, 0, 100), t="<<");
        let run = shape!(@s, ox+3.5*W, oy+8.*W, 3.25*W, W, c=(255, 0, 100), t=">>");
        for (bit_i, bit_j) in self.a_bits {
            disappear(s, bit_i, backspace);
            disappear(s, bit_i, run);
            disappear(s, bit_j, backspace);
            disappear(s, bit_j, run);
        }
        appear(s, self.k, backspace);
        disappear(s, self.zf, backspace);
        place(s, self.key, backspace);
        appear(s, self.zf, run);
        disappear(s, self.k, run);
        place(s, self.key, run);
    }
}

//=========================================================
// Slide

#[rustfmt::skip]
pub fn cpu(n_bytes: usize) -> Scenario {
    let mut slide = Slide::new(150., 60.);
    let s = &mut slide;

    //====================================================================

    let start = shape!(@s, 0, 0, W, W, c=(0, 255, 0), t="S");
    place(s, start, start);

    let set_0 = shape!(@s, 1.*W, 0, W, W, c=(255, 0, 0), t="0");
    let set_1 = shape!(@s, 2.*W, 0, W, W, c=(0, 255, 0), t="1");
    place(s, set_0, set_0);
    place(s, set_1, set_1);

    let gate_reset = shape!(@s, 3.*W, 0, W, W, c=(180, 0, 0), t="G");
    let op_reset = shape!(@s, 4.*W, 0, W, W, c=(180, 0, 0), t="OP");
    let j_reset = shape!(@s, 5.*W, 0, W, W, c=(180, 0, 0), t="J");
    let d_reset = shape!(@s, 6.*W, 0, W, W, c=(180, 0, 0), t="D");
    let ip_reset = shape!(@s, 7.*W, 0, W, W, c=(180, 0, 0), t="IP");
    place(s, gate_reset, gate_reset);
    place(s, op_reset, op_reset);
    place(s, j_reset, j_reset);
    place(s, d_reset, d_reset);
    place(s, ip_reset, ip_reset);

    let sh_i = shape!(@s, OX,        OY+W, W, W, Z=zz(0, -1, 0), c=grey(180));
    let sh_j = shape!(@s, OX+1.*W,   OY+W, W, W, Z=zz(0, -1, 1), c=grey(200));
    let sh_k = shape!(@s, OX+2.*W,   OY+W, W, W, Z=zz(0, -1, 2), c=grey(220));
    for (n, ijk) in [sh_i, sh_j, sh_k].into_iter().enumerate() {
        target(s, ijk, start);
        place(s, ijk, ijk);
        if n != 2 {
            appear(s, ijk, gate_reset);
        }
    }

    let zf = shape!(@s, OX, OY, 3.*W, W, Z=zz(0, -1, 0), c=(250, 0, 0));
    place(s, zf, zf);
    appear(s, zf, gate_reset);
    disappear(s, zf, set_1);

    //====================================================================
    // Opcode selection

    let ox = OX + 3. * (3.5 * W);
    let oy = OY;
    let isa_ox = ox;
    let isa_oy = oy;
    let nb = N_BITS as isize;
    let w2 = W / 2.;

    let op_mod = shape!(@s, ox, oy+3.*W, 4.*W, 1, c=(255, 0, 255));

    let target_opc = shape!(@s, ox+2.*W, oy+3.*W+1., 2.*W, W, Z=zz(nb, 1, 0), c=(0, 0, 200), t="OPC");
    let target_imm = shape!(@s, ox+2.*W, oy+4.*W+1., 2.*W, W, Z=zz(0, 0, 0),  c=(0, 0, 200), t="IMM");
    let target_ld  = shape!(@s, ox+2.*W, oy+5.*W+1., 2.*W, W, Z=zz(nb, 1, 0), c=(0, 0, 200), t="LD");
    let target_st  = shape!(@s, ox+2.*W, oy+6.*W+1., 2.*W, W, Z=zz(nb, 1, 0), c=(0, 0, 200), t="ST");
    let target_ls  = shape!(@s, ox+2.*W, oy+7.*W+1., 2.*W, W, Z=zz(nb, 1, 0), c=(0, 0, 200), t="LS");
    let target_ip  = shape!(@s, ox+2.*W, oy+8.*W+1., 2.*W, W, Z=zz(nb, 1, 0), c=(0, 0, 200), t="IP");
    let target_nop = shape!(@s, ox+2.*W, oy+9.*W+1., 2.*W, W, Z=zz(nb, 1, 0), c=(0, 0, 200), t="NOP");

    let opc: [Referer; N_BITS] = std::array::from_fn(|i| {
        shape!(@s, ox, oy+(3+i) as f32*W+1., w2, W, Z=zz(i as isize, 0, 0),
            c=(g(20*i), g(130+15*i), g(130+15*i)))
    });
    let ptr: [Referer; N_BITS] = std::array::from_fn(|i| {
        shape!(@s, ox+w2, oy+(3+i) as f32*W+1., w2, W,
            c=(g(20+20*i), g(20+20*i), g(145+15*i)))
    });
    let rip: [Referer; N_BITS] = std::array::from_fn(|i| {
        shape!(@s, ox+W, oy+(3+i) as f32*W+1., w2, W,
            c=(g(110+20*i), g(90+15*i), 0))
    });

    for bit in ptr.into_iter().chain(opc) {
        slide_out(s, bit, j_reset);
        slide_out(s, bit, d_reset);
        slide_out(s, bit, bit);
    }
    for bit in rip {
        slide_out(s, bit, ip_reset);
        slide_out(s, bit, j_reset);
        slide_out(s, bit, bit);
        target(s, bit, target_ip);
    }
    for bit in ptr {
        target(s, bit, target_ld);
        target(s, bit, target_st);
        target(s, bit, target_ls);
    }
    for bit in opc {
        target(s, bit, target_opc);
    }
    let targets = [target_opc, target_imm, target_ld, target_st, target_ls, target_ip, target_nop];
    for (a, t1) in targets.into_iter().enumerate() {
        appear_click(s, t1, op_mod);
        for (b, t2) in targets.into_iter().enumerate() {
            if a != b {
                disappear(s, t2, op_mod);
            }
        }
    }

    place(s, target_opc, target_opc);
    disappear(s, target_imm, target_imm);
    disappear(s, target_ld, target_ld);
    disappear(s, target_st, target_st);
    disappear(s, target_ls, target_ls);
    disappear(s, target_ip, target_ip);
    disappear(s, target_nop, target_nop);
    appear(s, target_imm, target_ld);
    appear(s, target_imm, target_ls);
    appear(s, target_imm, target_st);
    slide_in(s, target_opc, target_imm);
    slide_in(s, target_opc, target_ip);
    slide_in(s, target_opc, target_nop);
    appear(s, gate_reset, target_imm);

    //====================================================================
    // Branches

    let ox = OX;
    let bcc = shape!(@s, ox+3.*W, oy+0.*W, W, W, c=(0, 255, 0), t="CF");
    let bcs = shape!(@s, ox+4.*W, oy+0.*W, W, W, c=(255, 0, 0), t="CF");
    let beq = shape!(@s, ox+3.*W, oy+1.*W, W, W, c=(0, 255, 0), t="ZF");
    let bne = shape!(@s, ox+4.*W, oy+1.*W, W, W, c=(255, 0, 0), t="ZF");
    for b in [bcs, bcc, beq, bne] {
        slide_in(s, target_nop, b);
        disappear(s, target_ip, b);
        slide_in(s, b, b);
        slide_in(s, b, target_ip);
        slide_in(s, b, target_nop);
    }
    disappear(s, bcc, sh_k);
    appear(s, bcs, sh_k);
    disappear(s, beq, zf);
    appear(s, bne, zf);

    //====================================================================
    // Gates

    let mut dx = 6. * W;
    let mut gates1 = Vec::new();
    for name in ["id", "not"] {
        let step = shape!(@s, ox+dx, oy-W, W*2., W, c=(0, 0, 0), t=name);
        appear(s, step, target_imm);
        for ij in [sh_i, sh_j] {
            slide_in(s, ij, step);
        }
        place(s, step, step);
        for i in [1, 0] {
            let r = gate1(name, i);
            let n = i as usize;
            let case = shape!(@s, ox+dx, oy+i as f32*W, W, W, c=(g(160+20*n), g(80+10*n), 0), t=r);
            slide_out(s, case, gate_reset);
            target(s, step, case);
            slide_in(s, case, step);
            target(s, case, start);
            if i != 0 {
                disappear(s, case, sh_j);
            }
            target(s, if r != 0 { set_1 } else { set_0 }, case);
        }
        gates1.push(Gate { name, step });
        dx += 2. * W;
    }

    let mut gates2 = Vec::new();
    for name in ["or", "xor", "and"] {
        let step = shape!(@s, ox+dx, oy-W, W*2., W, c=(0, 0, 0), t=name);
        appear(s, step, target_imm);
        for ij in [sh_i, sh_j] {
            slide_in(s, ij, step);
        }
        place(s, step, step);
        for i in [1, 0] {
            for j in [1, 0] {
                let r = gate2(name, i, j);
                let n = (i + 2 * j) as usize;
                let case = shape!(@s, ox+dx+j as f32*W, oy+i as f32*W, W, W,
                    c=(g(160+20*n), g(80+10*n), 0), t=r);
                slide_out(s, case, gate_reset);
                target(s, step, case);
                slide_in(s, case, step);
                target(s, case, start);
                if i != 0 {
                    disappear(s, case, sh_i);
                }
                if j != 0 {
                    disappear(s, case, sh_j);
                }
                target(s, if r != 0 { set_1 } else { set_0 }, case);
            }
        }
        gates2.push(Gate { name, step });
        dx += 3. * W;
    }

    let mut gates3 = Vec::new();
    for name in ["add", "sub", "rsb"] {
        let step = shape!(@s, ox+dx, oy-W, W*2., W, c=(0, 0, 0), t=name);
        appear(s, step, target_imm);
        for ij in [sh_i, sh_j] {
            slide_in(s, ij, step);
        }
        place(s, step, step);
        for i in [1, 0] {
            for j in [1, 0] {
                for k in [1, 0] {
                    let (r0, r1) = gate3(name, i, j, k);
                    let n = (i + 2 * j + 4 * k) as usize;
                    let case = shape!(@s, ox+dx+(j+2*k) as f32*W, oy+i as f32*W, W, W,
                        c=(g(80+20*n), g(40+10*n), 0), t=format!("{r1}{r0}"));
                    slide_out(s, case, gate_reset);
                    target(s, step, case);
                    slide_in(s, case, step);
                    target(s, case, start);
                    if i != 0 {
                        disappear(s, case, sh_i);
                    }
                    if j != 0 {
                        disappear(s, case, sh_j);
                    }
                    if k != 0 {
                        disappear(s, case, sh_k);
                    }
                    target(s, if r0 != 0 { set_1 } else { set_0 }, case);
                    if r1 != 0 {
                        slide_out(s, sh_k, case);
                    } else {
                        slide_in(s, sh_k, case);
                    }
                }
            }
        }
        gates3.push(Gate { name, step });
        dx += 5. * W;
    }

    //====================================================================
    // Keyboard

    let key = shape!(@s, 8.*W, 0, 2.*W, 2.*W, Z=zz(0, -1, 0), c=(255, 0, 100), t="K");
    target(s, key, key);

    //====================================================================
    // Execution steps

    for i in 0..N_BITS {
        let step = shape!(@s, 0, W, W, W, Z=zz(i as isize, 1, 2), c=(200, 255, 200));
        target(s, start, step);
        place(s, step, step);
        target(s, step, gate_reset);
    }

    let ctx = ByteCtx {
        set_0,
        set_1,
        sh_i,
        sh_j,
        ip_reset,
        d_reset,
        j_reset,
        target_imm,
        target_ld,
        target_st,
        target_ls,
        target_ip,
        opc,
        ptr,
        rip,
    };

    let mut toggles = Vec::with_capacity(n_bytes*N_BITS);
    let mut outputs = vec![];
    // registers X, Y, A
    let regs: [Byte; N_REGS] = std::array::from_fn(|reg| {
        let byte = Byte::new(s, &ctx, ox + 3.5 * reg as f32 * W, oy + 3. * W, W, true, true, None, Some(reg));
        for (bit, ..) in byte.bits {
            outputs.push(bit.unwrap());
        }
        byte
    });

    // memory
    let r = 32;
    let oy_mem = oy + (N_BITS as f32 + 5.) * W;
    let mut bytes = Vec::with_capacity(n_bytes);
    for addr in 0..n_bytes {
        let i = addr % r;
        let j = addr / r;
        let byte = Byte::new(
            s,
            &ctx,
            ox + 3. * i as f32 * W,
            oy_mem + j as f32 * (N_BITS as f32 + 1.5) * W,
            W,
            false,
            true,
            Some(addr),
            None,
        );
        for (_, _, _, bit) in byte.bits {
            toggles.push(bit);
        }
        bytes.push(byte);
    }
    for addr in 0..n_bytes {
        let byte = &bytes[addr];
        let next_byte = &bytes[(addr + 1) % n_bytes];
        let ip = byte.ip.unwrap();
        for t in targets {
            target(s, t, ip);
        }
        disappear(s, ip, ip);
        target(s, byte.target_j.unwrap(), ip);
        appear(s, next_byte.ip.unwrap(), ip);
    }

    //====================================================================
    // Instruction set

    let mut isa = Isa {
        count: 0,
        ox: isa_ox + 4. * W,
        oy: isa_oy + 3. * W,
        gate_reset,
        op_reset,
        d_reset,
        ip_reset,
        target_opc,
        target_imm,
        target_ld,
        target_st,
        target_ls,
        target_ip,
        opc: ctx.opc,
        a_bits: std::array::from_fn(|i| (regs[2].bits[i].0.unwrap(), regs[2].bits[i].1.unwrap())),
        k: sh_k,
        zf,
        key,
        bcc,
        bcs,
        beq,
        bne,
    };
    isa.build(s, &regs, &gates1, &gates2, &gates3);

    //====================================================================
    // Main sequence

    anim!(@s, target_opc => Appear);
    anim!(@s, target_imm => Appear);
    anim!(@s, target_imm => Target(TX, TY));
    anim!(@s, target_ip => Target(TX, TY));
    anim!(@s, target_ld => Disappear);
    anim!(@s, target_st => Disappear);
    anim!(@s, target_ls => Disappear);
    anim!(@s, target_ip => Disappear);
    anim!(@s, target_nop => Disappear);

    anim!(@s, d_reset => Target(TX, TY));
    anim!(@s, j_reset => Target(TX, TY));
    anim!(@s, ip_reset => Target(TX, TY));
    anim!(@s, op_reset => Target(TX, TY));
    anim!(@s, set_0 => Target(TX, TY));

    //====================================================================
    // Simple multiply program by repeated additions

    let program: &[u8] = &[
        0b1101000, 5, // LDX #
        0b1101001, 6, // LDY #
        0b1110000, 8,         // JMP .test
        0b1000011, // dec Y
        0b11010,   // add X
        0b1100001, // test Y
        0b1110111, 6,         // BNE
        0b1001000, // KEY
    ];
    let mut default = vec![];
    for byte in program {
        for j in 0..8 {
            default.push((byte >> j) & 1);
        }
    }

    let inputs = toggles.into_iter().map(|r| Input { at: s.area(r), max: 1 }).collect();
    Scenario {
        slide,
        inputs,
        default: Case(default),
        outputs,
        validate: None,
        target: Area::square(TX, TY, W/2.),
        done: None,
        clicks: 5400,
    }
}
