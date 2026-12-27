#![cfg_attr(target_arch = "wasm32", no_main)]

#[cfg(target_arch = "wasm32")]
mod wasm;

#[cfg(not(target_arch = "wasm32"))]
mod bench;
#[cfg(not(target_arch = "wasm32"))]
mod cli;
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    cli::main();
}

#[cfg(test)]
mod test {
    use powerpointrs as ppt;

    #[cfg(feature = "pptx_format")]
    #[test]
    fn test_serialize() {
        let slide = ppt::experiments::rule110(5, 5).slide;
        ppt::package::Deck::from(slide).save("out.pptx").unwrap();
    }

    #[test]
    fn test_rule110_exhaustive() {
        let s = ppt::experiments::rule110(5, 5);
        crate::cli::check("", &s, &ppt::runners::all(), None, None, None, true, false).unwrap();
    }
}
