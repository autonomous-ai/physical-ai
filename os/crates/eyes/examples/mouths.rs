//! For a count on films (`tools/brain-counts/thing-or-somebody/yawns_in_films.py`): what the mesh says of the largest face's mouth, look by look, by the lamp's own
//! finder and its own crop. Reads pictures of WIDE x HIGH points, three bytes each, from stdin and prints a line a look; no picture is kept.
//!
//!     ffmpeg -i FILM -vf fps=4,scale=640:480 -f rawvideo -pix_fmt rgb24 - | mouths FINDER MESH 640 480 4
//!
//! The second, the face's height of the picture's, its middle from left and from above, the lips' gap over the face's height (`mesh::mouth_open`), the mouth's width
//! and both eyes' opening over the distance between the eyes, how far the nose stands off their middle, and that distance over the face's height; "-" where there is no face.
use pai_eyes::{faces::Detector, mesh, picture::Picture};
use std::io::{Read, Write};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().collect();
    let [_, finder, model, wide, high, each_s] = args.as_slice() else {
        return Err("usage: mouths FINDER MESH WIDE HIGH LOOKS_A_SECOND".into());
    };
    let (wide, high, each_s): (usize, usize, f32) = (wide.parse()?, high.parse()?, each_s.parse()?);
    let finder = Detector::load(Path::new(finder))?;
    let mut mesh = mesh::Mesh::load(Path::new(model))?;
    let (mut from, mut out) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut rgb = vec![0; wide * high * 3];
    let mut look = 0.0;
    while from.read_exact(&mut rgb).is_ok() {
        let at_s = look / each_s;
        look += 1.0;
        let picture = Picture::from_rgb(&rgb, wide, high)?;
        let faces = finder.find(&picture)?;
        let heights: Vec<f32> = faces.iter().map(|face| face.height).collect();
        let Some(face) = mesh::largest_face(&heights).map(|at| &faces[at]) else {
            writeln!(out, "{at_s} -")?;
            continue;
        };
        let Some(marks) = mesh.landmarks(&picture, face)? else {
            writeln!(out, "{at_s} -")?;
            continue;
        };
        let point = |at: usize| (marks[at * 3], marks[at * 3 + 1]);
        let apart = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0).hypot(b.1 - a.1);
        let middle = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let eyes = apart(
            middle(point(33), point(133)),
            middle(point(362), point(263)),
        );
        let Some(open) = mesh::mouth_open(&marks).filter(|_| eyes > 1e-3) else {
            writeln!(out, "{at_s} -")?;
            continue;
        };
        let width = apart(point(61), point(291)) / eyes;
        let lids = (apart(point(159), point(145)) + apart(point(386), point(374))) / 2.0 / eyes;
        // How far the face is turned: the nose's tip off the middle between the eyes, along the line of the eyes, over their distance. 0 is straight on.
        let (left, right) = (
            middle(point(33), point(133)),
            middle(point(362), point(263)),
        );
        let between = middle(left, right);
        let turned = ((point(1).0 - between.0) * (right.0 - left.0)
            + (point(1).1 - between.1) * (right.1 - left.1))
            / (eyes * eyes);
        // And how far the eyes are apart over the face's height: a face seen from the side has them close.
        let apart_of = eyes / apart(point(10), point(152)).max(1e-3);
        let (filled_x, filled_y) = (picture.filled.0 as f32, picture.filled.1 as f32);
        let (x, y) = (
            (face.x + face.width / 2.0) / filled_x,
            (face.y + face.height / 2.0) / filled_y,
        );
        writeln!(
            out,
            "{at_s} {:.3} {x:.3} {y:.3} {open:.4} {width:.3} {lids:.3} {turned:.3} {apart_of:.3}",
            face.height / filled_y
        )?;
    }
    Ok(())
}
