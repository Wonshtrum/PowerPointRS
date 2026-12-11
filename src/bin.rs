use std::time::Instant;

mod bench;

use powerpointrs::{
    experiments,
    runners::{
        self,
        basic::{PresentationCached, PresentationFiltered, PresentationRaw},
        minimal::Presentation as PresentationMinimal,
        Runner,
    },
    Color,
};

fn main() {
    let reports = bench::bench(&runners::all(), &bench::scenarios());
    bench::print(&reports);
    return;

    let slide = experiments::rule110(60, 60);
    let width = slide.width;
    let mut presentation = PresentationMinimal::new(slide, 0., 20.).unwrap();
    // let mut presentation = BasicPresentation::from(slide);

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
    println!("iterations: {}", presentation.iters);
}
