// One line for every look: time in microseconds, then xmin ymin xmax ymax score for each box.
// Output: time and each published (track ID, xmin, ymin, xmax, ymax, confidence).
use pai_eyes::{
    bus_out::{Ids, message},
    faces::Face,
};
use std::io::{self, BufRead};
fn main() {
    let mut ids = Ids::default();
    for line in io::stdin().lock().lines().map(Result::unwrap) {
        let mut words = line.split_whitespace();
        let at = words.next().unwrap().parse::<u64>().unwrap();
        let b = words.map(|s| s.parse::<f32>().unwrap()).collect::<Vec<_>>();
        let faces = b
            .chunks(5)
            .map(|a| Face {
                x: a[0] * 640.,
                y: a[1] * 480.,
                width: (a[2] - a[0]) * 640.,
                height: (a[3] - a[1]) * 480.,
                score: a[4],
                marks: [(0., 0.); 5],
            })
            .collect::<Vec<_>>();
        let msg = message(&faces, &[], (640, 480), &mut ids, at);
        print!("{at}");
        for f in msg.faces {
            print!(
                " {} {:.5} {:.5} {:.5} {:.5} {:.5}",
                f.id, f.xmin, f.ymin, f.xmax, f.ymax, f.confidence
            );
        }
        println!();
    }
}
