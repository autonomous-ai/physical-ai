//! prints MODEL RAW JOBS OUT: of each line of JOBS, `first<TAB>samples`, in RAW (16 kHz, 16 bit, one channel) the print, 192 floats, zeros where none.
use pai_same_voice::Voice;
use std::{io::Write, path::Path};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let voice = Voice::load(Path::new(&a[1])).unwrap();
    let raw = std::fs::read(&a[2]).unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(&a[4]).unwrap());
    for line in std::fs::read_to_string(&a[3]).unwrap().lines() {
        let (first, many) = line.split_once('\t').unwrap();
        let (first, many): (usize, usize) = (first.parse().unwrap(), many.parse().unwrap());
        let x: Vec<f32> = raw[2 * first..2 * (first + many)].chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0).collect();
        let print = voice.embedding(&x).unwrap_or_else(|_| vec![0.0; 192]);
        for v in print { out.write_all(&v.to_le_bytes()).unwrap(); }
    }
}
