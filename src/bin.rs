use std::time::Instant;

use powerpointrs::{
    experiments,
    runners::{
        basic::Presentation as BasicPresentation, minimal::Presentation as MinimalPresentation,
    },
    Color,
};

fn main() {
    let w = 3;
    let h = 3;
    //let slide = experiments::wireworld(h, w);
    //let presentation = MinimalPresentation::from(slide, (0., 2.));
    let slide = experiments::rule110(5, 5);
    let presentation = MinimalPresentation::from(slide, (0., 20.));
    let ir = powerpointrs::runners::compiled::Ir::from_min(&presentation);
    powerpointrs::runners::compiled::footer(&presentation.names);
    let _ = powerpointrs::runners::compiled::process(&ir, 10_000);
    powerpointrs::runners::compiled::footer(&presentation.names);
    return;
    let slide = experiments::rule110(60, 60);
    let width = slide.width;
    let mut presentation = MinimalPresentation::from(slide, (0., 20.));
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
    println!("{}", presentation.render(1., Color::WHITE));
    println!("iterations: {}", presentation.iters);
}
