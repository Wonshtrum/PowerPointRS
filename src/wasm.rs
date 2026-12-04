#![no_main]

use powerpointrs::{
    console, experiments,
    runners::{basic::PresentationRaw as Presentation, ClickResult, Runner},
    Color,
};

#[no_mangle]
pub extern "C" fn main() -> Box<Presentation> {
    powerpointrs::host::setup_panic();
    // let slide = experiments::test();
    // let slide = experiments::sort();
    // let slide = experiments::life(20, 36);
    let slide = experiments::rule110(60, 60);
    Box::new(Presentation::new(slide, 0., 0.).unwrap())
}

#[no_mangle]
pub extern "C" fn display(presentation: &Presentation) {
    console!("{presentation:#?}");
}
#[no_mangle]
pub extern "C" fn print(presentation: &Presentation, scale: f32) {
    console!("{}", presentation.render(scale, Color::WHITE));
}

#[no_mangle]
pub extern "C" fn click(presentation: &mut Presentation, x: f32, y: f32, n: usize) {
    for _ in 0..n {
        if let ClickResult::Halt = presentation.click(x, y) {
            console!("nothing under!");
            return;
        }
    }
}

const DYNAMIC: usize = 0;
const CONSTANT: usize = 1;

#[no_mangle]
pub extern "C" fn get_vbo_ptr(presentation: &mut Presentation, index: usize) -> *mut u8 {
    match index {
        DYNAMIC => presentation.states_dyn.as_mut_ptr() as _,
        CONSTANT => presentation.states_const.as_mut_ptr() as _,
        _ => 0 as _,
    }
}
#[no_mangle]
pub extern "C" fn get_vbo_size(presentation: &mut Presentation, index: usize) -> usize {
    match index {
        DYNAMIC => presentation.states_dyn.len(),
        CONSTANT => presentation.states_const.len(),
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn get_subdata_slice(presentation: &mut Presentation) -> *const u8 {
    &presentation.cache_data as *const _ as _
}

#[no_mangle]
pub extern "C" fn get_width(presentation: &mut Presentation) -> f32 {
    presentation.width
}
#[no_mangle]
pub extern "C" fn get_height(presentation: &mut Presentation) -> f32 {
    presentation.height
}
