use powerpointrs::{
    console, experiments,
    runners::{basic::PresentationRaw as Presentation, ClickResult, Runner},
    scenario::Input,
    Area,
};

#[repr(C)]
pub struct Marker {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    n: u8,
    max: u8,
}
impl Marker {
    fn target(a: Area) -> Self {
        Self {
            x: a.x,
            y: a.y,
            w: a.w,
            h: a.h,
            n: 0,
            max: 0,
        }
    }
    fn input(i: Input, n: u8) -> Self {
        Self {
            x: i.at.x,
            y: i.at.y,
            w: i.at.w,
            h: i.at.h,
            n,
            max: i.max,
        }
    }
}

pub struct Demo {
    presentation: Presentation,
    markers: Vec<Marker>,
}

#[no_mangle]
pub extern "C" fn main(n: usize) -> Box<Demo> {
    powerpointrs::host::setup_panic();
    let s = match n {
        //0 => experiments::test(),
        0 => experiments::sort(),
        1 => experiments::rule110(60, 60),
        2 => experiments::life(20, 36),
        3 => experiments::wireworld(20, 40),
        4 => experiments::cpu(16),
        5 => experiments::brainfuck(65, 10, 16, 6, 3),
        _ => panic!("unknown scenario"),
    };
    let presentation = Presentation::new(s.slide, s.target.x, s.target.y).unwrap();
    let markers = [Marker::target(s.target)]
        .into_iter()
        .chain(
            s.inputs
                .iter()
                .enumerate()
                .map(|(i, input)| Marker::input(*input, s.default.0.get(i).copied().unwrap_or(0))),
        )
        .collect();
    Box::new(Demo {
        presentation,
        markers,
    })
}

const CONTINUE: usize = 0;
const UPDATE: usize = 1;
const HALT: usize = 2;
#[no_mangle]
pub extern "C" fn click(demo: &mut Demo, x: f32, y: f32, n: usize) -> usize {
    for _ in 0..n {
        match demo.presentation.click(x, y) {
            ClickResult::Continue => {}
            ClickResult::Update => return UPDATE,
            ClickResult::Halt => {
                console!("nothing under!");
                return HALT;
            }
        }
    }
    CONTINUE
}

const DYNAMIC: usize = 0;
const CONSTANT: usize = 1;
const TEXT: usize = 2;
const MARKER: usize = 3;

#[no_mangle]
pub extern "C" fn get_data_ptr(demo: &mut Demo, index: usize) -> *mut u8 {
    match index {
        DYNAMIC => demo.presentation.states_dyn.as_mut_ptr().cast(),
        CONSTANT => demo.presentation.states_const.as_mut_ptr().cast(),
        TEXT => demo.presentation.text_data.as_mut_ptr(),
        MARKER => demo.markers.as_mut_ptr().cast(),
        _ => core::ptr::null_mut(),
    }
}
#[no_mangle]
pub extern "C" fn get_data_size(demo: &mut Demo, index: usize) -> usize {
    match index {
        DYNAMIC => demo.presentation.states_dyn.len(),
        CONSTANT => demo.presentation.states_const.len(),
        TEXT => demo.presentation.text_data.len(),
        MARKER => demo.markers.len(),
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn get_subdata_slice(demo: &mut Demo) -> *const u8 {
    core::ptr::addr_of!(demo.presentation.cache_data).cast()
}

#[no_mangle]
pub extern "C" fn get_width(demo: &mut Demo) -> f32 {
    demo.presentation.width
}
#[no_mangle]
pub extern "C" fn get_height(demo: &mut Demo) -> f32 {
    demo.presentation.height
}
