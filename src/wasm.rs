#![no_main]

use powerpointrs::{console, experiments, runners::basic::Presentation, Color};

#[unsafe(no_mangle)]
pub extern "C" fn main() -> Box<Presentation> {
    powerpointrs::host::setup_panic();
    // let slide = experiments::test();
    // let slide = experiments::sort();
    //let slide = experiments::rule110(60, 60);
    //let slide = experiments::life(20, 36);
    let slide = experiments::wireworld(50, 70);
    Box::new(Presentation::from(slide))
}

#[unsafe(no_mangle)]
pub extern "C" fn display(presentation: &Presentation) {
    console!("{presentation:#?}");
}
#[unsafe(no_mangle)]
pub extern "C" fn print(presentation: &Presentation, scale: f32) {
    console!("{}", presentation.render(scale, Color::WHITE));
}

#[unsafe(no_mangle)]
pub extern "C" fn click(presentation: &mut Presentation, x: f32, y: f32, n: usize) -> bool {
    for _ in 0..n {
        match presentation.click(x, y) {
            Ok(false) => continue,
            Ok(true) => return true,
            Err(()) => {
                console!("nothing under!");
                return true;
            }
        }
    }
    false
}

const DYNAMIC: usize = 0;
const CONSTANT: usize = 1;

#[unsafe(no_mangle)]
pub extern "C" fn get_vbo_ptr(presentation: &mut Presentation, index: usize) -> *mut u8 {
    match index {
        DYNAMIC => presentation.states_dyn.as_mut_ptr() as _,
        CONSTANT => presentation.states_const.as_mut_ptr() as _,
        _ => 0 as _,
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn get_vbo_size(presentation: &mut Presentation, index: usize) -> usize {
    match index {
        DYNAMIC => presentation.states_dyn.len(),
        CONSTANT => presentation.states_const.len(),
        _ => 0,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn get_subdata_slice(presentation: &mut Presentation) -> *const u8 {
    &presentation.cache_data as *const _ as _
}

#[unsafe(no_mangle)]
pub extern "C" fn get_width(presentation: &mut Presentation) -> f32 {
    presentation.width
}
#[unsafe(no_mangle)]
pub extern "C" fn get_height(presentation: &mut Presentation) -> f32 {
    presentation.height
}
