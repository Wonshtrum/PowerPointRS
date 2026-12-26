#![cfg_attr(target_arch = "wasm32", no_main)]

#[cfg(target_arch = "wasm32")]
mod wasm;

#[cfg(not(target_arch = "wasm32"))]
mod bench;
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let reports = bench::bench(&powerpointrs::runners::all(), &bench::scenarios());
    bench::print(&reports);
}

#[cfg(test)]
mod test {
    use powerpointrs as ppt;
    use ppt::{
        runners::{basic::PresentationRaw, minimal::Presentation as PresentationMin, Runner},
        Color,
    };
    use std::time::Instant;

    #[cfg(feature = "pptx_format")]
    #[test]
    fn test_serialize() {
        //let slide = experiments::test();
        let slide = ppt::experiments::rule110(5, 5);
        ppt::package::Deck::from(slide).save("out.pptx").unwrap();
    }

    #[test]
    fn test_term_brainfuck() {
        let slide = ppt::experiments::brainfuck(65, 10, 15, 6, 3);
        let mut presentation = PresentationRaw::new(slide, 0., 20.).unwrap();
        presentation.click(11., 61.).unwrap();
        let start = Instant::now();
        for _ in 0..2800 {
            presentation.click(1., 51.).unwrap();
        }
        println!("{:?}", start.elapsed());
        println!("{}", presentation.render_term(1., Color::WHITE));
    }

    #[test]
    fn test_term_rule110() {
        let slide = ppt::experiments::rule110(60, 60);
        let width = slide.width;
        let mut presentation = PresentationMin::new(slide, 0., 20.).unwrap();

        let clicks = [
            // trigger main
            (15., 15.),
            // set rule 110 (0b01101110)
            (22., 4.),
            (26., 4.),
            (34., 4.),
            (38., 4.),
            (42., 4.),
            // set initial state
            (width, 10.),
        ];
        for (x, y) in clicks {
            presentation.click(x, y).unwrap();
        }

        let start = Instant::now();
        for _ in 0..26500 {
            presentation.click(0., 20.).unwrap();
        }
        println!("{:?}", start.elapsed());
        println!("{}", presentation.render_flat(1., Color::WHITE));
    }
}
