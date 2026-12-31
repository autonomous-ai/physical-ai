//! The window that turns with the head: between a film (`tools/film-for-the-eyes`, or any program that writes one JPEG behind the other) and the eyes. Of a film larger
//! than the picture it gives the piece the lens would see from where the joints say the head points now. For a test lamp, never for a lamp of anybody's.
//!
//! **What a film in a window can't be:** it has a fixed eye, no depth, and its rim. What the lamp does at the edge of the film is no fault of the lamp. The base and the head really
//! turn meanwhile: the room is empty, or people there know.
//!
//! It is laid at `/usr/bin/rpicam-vid` and begins the film's own program behind it, with the film's size for the picture's. It ends with either of the two. Whoever shuts the lamp's sight
//! ends it as a camera's.
//!
//! The window moves by the eyes' own reckoning (`head_settle::picture_moved`), so what stands still in the film stands still in the room for the eyes and for the body alike, at each size.
//! The film's middle lies where the head pointed as the film began. A camera's rest ends this program, so that is kept in a file, for as long as it is the same play.
//! Beyond the rim it goes on into plain grey: held there instead, the head's turn would look like a person who moves.
//! The head's tilt to the side is left out, and that the arm carries the lens elsewhere.
//!
//! `test/film_window`, once a second: which play, how many pictures, when the first went out (the bus's clock), the aim, how much is beyond the rim, how old the joints are.
//!
//! What it is told, by the unit's environment:
//!
//! - `PAI_FILM_SOURCE`: the film's program
//! - `PAI_FILM_SIZE`: the film's size, WIDTHxHEIGHT
//! - `PAI_FILM_PLAY`: a file that says which play it is (when it began); another content is another play
//! - `PAI_FILM_AIM`: where the aim at its beginning is kept
//! - `PAI_FILM_RATE`: pictures a second at most; without it, what the eyes ask for
// calls C: libjpeg-turbo, for the cut and the packing (below).
#![allow(unsafe_code)]

use mozjpeg_sys::*;
use pai_bus::{Bus, Kind};
use pai_ipc::monotonic_us;
use pai_msgs::{
    JointState,
    head_settle::{aim, aim_speeds, picture_moved},
};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// A word on the joints older than this says nothing of now (the body gives twelve a second).
const JOINTS_OLD_MS: u64 = 300;
/// Slower than this it is the reading that trembles and not the head: the eyes' own bar (`speaking::HEAD_MOVED_RADIANS_A_SECOND`), 25 counts a second.
const STILL: f64 = 25.0 * std::f64::consts::TAU / 4_096.0;

/// Where the head points at `now_ms`: where it was as the joints were read, carried on by how fast it turned. And how old that word is.
fn aim_now(joints: &JointState, read_ms: u64, now_ms: u64) -> Option<([f64; 2], u64)> {
    let at = aim(joints)?;
    let old = now_ms.saturating_sub(read_ms);
    let [yaw, _, down] = aim_speeds(joints);
    let on = |at: f64, speed: f64| {
        let turning = old <= JOINTS_OLD_MS && speed.is_finite() && speed.abs() > STILL;
        at + if turning {
            speed * old as f64 / 1_000.0
        } else {
            0.0
        }
    };
    Some(([on(at[0], yaw), on(at[1], down)], old))
}

/// The window's left upper corner in the film. It may lie beyond it.
fn corner(film: [usize; 2], window: [usize; 2], start: [f64; 2], now: [f64; 2]) -> [i64; 2] {
    let moved = picture_moved(start, now);
    std::array::from_fn(|axis| {
        let middle = (film[axis] as f64 - window[axis] as f64) / 2.0;
        (middle - f64::from(moved[axis]) * window[axis] as f64).round() as i64
    })
}

/// How much of the window lies beyond the film, 0 to 1.
fn beyond(film: [usize; 2], window: [usize; 2], corner: [i64; 2]) -> f64 {
    let on: [f64; 2] = std::array::from_fn(|axis| {
        let from = corner[axis].max(0);
        let to = (corner[axis] + window[axis] as i64).min(film[axis] as i64);
        (to - from).max(0) as f64 / window[axis] as f64
    });
    1.0 - on[0] * on[1]
}

/// Which play the film is in, and where the head pointed as it began: kept across a camera's rest, and new with another play.
fn start_aim(kept: &str, play: &str, now: [f64; 2]) -> ([f64; 2], Option<String>) {
    let same = serde_json::from_str::<serde_json::Value>(kept)
        .ok()
        .filter(|kept| kept["play"] == play)
        .and_then(|kept| Some([kept["aim"][0].as_f64()?, kept["aim"][1].as_f64()?]));
    match same {
        Some(aim) => (aim, None),
        None => (
            now,
            Some(serde_json::json!({ "play": play, "aim": now }).to_string()),
        ),
    }
}

/// The whole pictures out of what came, and what is left of the next.
fn pictures(came: &mut Vec<u8>) -> Option<Vec<u8>> {
    let mut newest = None;
    while let Some(from) = came.windows(2).position(|two| two == [0xff, 0xd8]) {
        let Some(to) = came[from + 2..]
            .windows(2)
            .position(|two| two == [0xff, 0xd9])
        else {
            came.drain(..from);
            return newest;
        };
        newest = Some(came[from..from + to + 4].to_vec());
        came.drain(..from + to + 4);
    }
    newest
}

// calls C: libjpeg-turbo through mozjpeg-sys, in libjpeg's documented order, on buffers each call owns; its errors unwind as panics, as in `look_decode`.
unsafe extern "C-unwind" fn error_exit(cinfo: &mut jpeg_common_struct) {
    let code = unsafe { (*cinfo.err).msg_code };
    std::panic::resume_unwind(Box::new(format!("libjpeg error {code}")));
}

unsafe extern "C-unwind" fn output_message(_cinfo: &mut jpeg_common_struct) {}

fn errors() -> Box<jpeg_error_mgr> {
    let mut err: Box<jpeg_error_mgr> = Box::new(unsafe { std::mem::zeroed() });
    unsafe { jpeg_std_error(&mut err) };
    err.error_exit = Some(error_exit);
    err.output_message = Some(output_message);
    err
}

struct Unpack(jpeg_decompress_struct);
impl Drop for Unpack {
    fn drop(&mut self) {
        unsafe { jpeg_destroy_decompress(&mut self.0) };
    }
}

struct Pack(jpeg_compress_struct, *mut u8);
impl Drop for Pack {
    fn drop(&mut self) {
        unsafe {
            jpeg_destroy_compress(&mut self.0);
            libc::free(self.1.cast());
        }
    }
}

/// The window's piece of `jpeg`, three bytes a pixel (brightness and the two colours), grey where the film ends; and the film's size.
fn cut(
    jpeg: &[u8],
    window: [usize; 2],
    place: impl FnOnce([usize; 2]) -> [i64; 2],
) -> (Vec<u8>, [usize; 2]) {
    let mut err = errors();
    let mut unpack = Unpack(unsafe { std::mem::zeroed() });
    let cinfo = &mut unpack.0;
    cinfo.common.err = &mut *err;
    unsafe {
        jpeg_create_decompress(cinfo);
        jpeg_mem_src(cinfo, jpeg.as_ptr(), jpeg.len() as _);
        jpeg_read_header(cinfo, 1);
    }
    let film = [cinfo.image_width as usize, cinfo.image_height as usize];
    let corner = place(film);
    let mut out = vec![128u8; window[0] * window[1] * 3];
    let from: [usize; 2] =
        std::array::from_fn(|axis| corner[axis].clamp(0, film[axis] as i64) as usize);
    let to: [usize; 2] = std::array::from_fn(|axis| {
        (corner[axis] + window[axis] as i64).clamp(0, film[axis] as i64) as usize
    });
    if from[0] >= to[0] || from[1] >= to[1] {
        return (out, film);
    }
    cinfo.out_color_space = J_COLOR_SPACE::JCS_YCbCr;
    cinfo.dct_method = J_DCT_METHOD::JDCT_IFAST;
    cinfo.do_fancy_upsampling = 0;
    unsafe { jpeg_start_decompress(cinfo) };
    let (mut left, mut wide) = (from[0] as JDIMENSION, (to[0] - from[0]) as JDIMENSION);
    unsafe {
        // Moves the left edge back to where a block begins.
        jpeg_crop_scanline(cinfo, &mut left, &mut wide);
        if from[1] > 0 {
            jpeg_skip_scanlines(cinfo, from[1] as JDIMENSION);
        }
    }
    let mut row = vec![0u8; cinfo.output_width as usize * 3];
    let across = (from[0] - left as usize) * 3..(to[0] - left as usize) * 3;
    let (x, y) = (
        (from[0] as i64 - corner[0]) as usize * 3,
        (from[1] as i64 - corner[1]) as usize,
    );
    let (mut sum, mut count) = (0u64, 0u64);
    for line in 0..to[1] - from[1] {
        let mut at = row.as_mut_ptr();
        if unsafe { jpeg_read_scanlines(cinfo, &mut at, 1) } == 0 {
            break;
        }
        let begins = (y + line) * window[0] * 3 + x;
        out[begins..begins + across.len()].copy_from_slice(&row[across.clone()]);
        sum += u64::from(row[across.start]) + u64::from(row[across.end - 3]);
        count += 2;
    }
    unsafe { jpeg_abort_decompress(cinfo) };
    if across.len() < window[0] * 3 || to[1] - from[1] < window[1] {
        // As bright as the film at its sides, so that the rim is no edge the eyes look at.
        let grey = u8::try_from(sum / count.max(1)).unwrap_or(128);
        for (line, whole) in out.chunks_exact_mut(window[0] * 3).enumerate() {
            let on = (y..y + to[1] - from[1]).contains(&line);
            for (pixel, bytes) in whole.chunks_exact_mut(3).enumerate() {
                if !on || !(x..x + across.len()).contains(&(pixel * 3)) {
                    bytes[0] = grey;
                }
            }
        }
    }
    (out, film)
}

fn pack(pixels: &[u8], window: [usize; 2], quality: i32) -> Vec<u8> {
    let mut err = errors();
    let mut pack = Pack(unsafe { std::mem::zeroed() }, std::ptr::null_mut());
    let mut size = 0;
    unsafe {
        let cinfo = &mut pack.0;
        cinfo.common.err = &mut *err;
        jpeg_create_compress(cinfo);
        jpeg_mem_dest(cinfo, &mut pack.1, &mut size);
        cinfo.image_width = window[0] as JDIMENSION;
        cinfo.image_height = window[1] as JDIMENSION;
        cinfo.input_components = 3;
        cinfo.in_color_space = J_COLOR_SPACE::JCS_YCbCr;
        jpeg_c_set_int_param(
            cinfo,
            J_INT_PARAM::JINT_COMPRESS_PROFILE,
            JINT_COMPRESS_PROFILE_VALUE::JCP_FASTEST as _,
        );
        jpeg_set_defaults(cinfo);
        jpeg_set_quality(cinfo, quality, 1);
        cinfo.dct_method = J_DCT_METHOD::JDCT_IFAST;
        // As the lens gives them: half the colours across, all of them down.
        (*cinfo.comp_info).h_samp_factor = 2;
        (*cinfo.comp_info).v_samp_factor = 1;
        jpeg_start_compress(cinfo, 1);
        for row in pixels.chunks_exact(window[0] * 3) {
            let row = row.as_ptr();
            jpeg_write_scanlines(cinfo, &row, 1);
        }
        jpeg_finish_compress(cinfo);
        std::slice::from_raw_parts(pack.1, size as usize).to_vec()
    }
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |at| at.as_millis() as u64)
}

fn told(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|told| !told.is_empty())
}

fn size_of(words: &str) -> Option<[usize; 2]> {
    let (width, height) = words.split_once('x')?;
    Some([width.parse().ok()?, height.parse().ok()?])
}

/// What the eyes ask of a camera: `--width W --height H --framerate F`.
fn asked(words: &[String]) -> Option<([usize; 2], f64)> {
    let of = |key: &str| {
        words
            .iter()
            .position(|word| word == key)
            .and_then(|at| words.get(at + 1))
    };
    Some((
        [of("--width")?.parse().ok()?, of("--height")?.parse().ok()?],
        of("--framerate")
            .and_then(|rate| rate.parse().ok())
            .unwrap_or(15.0),
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (window, rate) = asked(&words).ok_or("--width and --height")?;
    let rate = told("PAI_FILM_RATE")
        .and_then(|rate| rate.parse().ok())
        .unwrap_or(rate);
    let source = told("PAI_FILM_SOURCE").ok_or("PAI_FILM_SOURCE")?;
    let film = told("PAI_FILM_SIZE")
        .as_deref()
        .and_then(size_of)
        .ok_or("PAI_FILM_SIZE")?;
    let (play_file, aim_file) = (told("PAI_FILM_PLAY"), told("PAI_FILM_AIM"));
    let mut behind = Command::new(source)
        .args([
            "--codec",
            "mjpeg",
            "--width",
            &film[0].to_string(),
            "--height",
            &film[1].to_string(),
            "-o",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut pipe = behind.stdout.take().ok_or("no pipe")?;
    // The newest picture only: whoever is slow misses some and gets none late.
    let newest = Arc::new((Mutex::new((None::<Vec<u8>>, false)), Condvar::new()));
    let gives = Arc::clone(&newest);
    std::thread::spawn(move || {
        let (mut came, mut some) = (Vec::new(), vec![0; 1 << 16]);
        while let Ok(count @ 1..) = pipe.read(&mut some) {
            came.extend_from_slice(&some[..count]);
            if let Some(picture) = pictures(&mut came) {
                gives.0.lock().unwrap().0 = Some(picture);
                gives.1.notify_one();
            }
        }
        gives.0.lock().unwrap().1 = true;
        gives.1.notify_one();
    });
    let bus = Bus::from_environment()?;
    let mut says = bus
        .publisher("test/film_window", Kind::Latest, "film_window")
        .ok();
    let mut out = std::io::stdout().lock();
    let (mut start, mut last, mut cost) = (None, None, Duration::ZERO);
    let (mut sent, mut first_out, mut said_at) = (0u64, None, None::<Instant>);
    let mut due = Instant::now();
    loop {
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        let picture = {
            let mut held = newest.0.lock().unwrap();
            loop {
                if let Some(picture) = held.0.take() {
                    break picture;
                }
                if held.1 {
                    return Err("the film's program has ended".into());
                }
                held = newest.1.wait(held).unwrap();
            }
        };
        let begins = Instant::now();
        due = (due + Duration::from_secs_f64(1.0 / rate)).max(begins);
        // Where it will point as the picture goes out, which is when the eyes take it for made.
        let word = bus
            .latest(JointState::TOPIC)
            .ok()
            .flatten()
            .filter(|word| !word.expired);
        let now = word.and_then(|word| {
            let joints = word.parse::<JointState>().ok()?;
            aim_now(
                &joints,
                word.header.at_unix_ms,
                unix_ms() + cost.as_millis() as u64,
            )
        });
        let old = now.map(|(_, old)| old);
        last = now.map(|(aim, _)| aim).or(last);
        if let (None, Some(aim)) = (start, last) {
            let play = play_file
                .as_deref()
                .and_then(|file| std::fs::read_to_string(file).ok())
                .unwrap_or_default();
            let kept = aim_file
                .as_deref()
                .and_then(|file| std::fs::read_to_string(file).ok())
                .unwrap_or_default();
            let (at, keep) = start_aim(&kept, &play, aim);
            if let (Some(file), Some(keep)) = (aim_file.as_deref(), keep) {
                std::fs::write(file, keep)?;
            }
            start = Some(at);
        }
        let mut hangs = 0.0;
        let (pixels, _) = cut(&picture, window, |film| {
            let at = match (start, last) {
                (Some(start), Some(now)) => corner(film, window, start, now),
                _ => corner(film, window, [0.0; 2], [0.0; 2]),
            };
            hangs = beyond(film, window, at);
            at
        });
        let picture = pack(&pixels, window, 85);
        out.write_all(&picture)?;
        out.flush()?;
        cost = (cost * 3 + begins.elapsed()) / 4;
        sent += 1;
        first_out.get_or_insert_with(monotonic_us);
        if said_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
            said_at = Some(Instant::now());
            if let Some(says) = says.as_mut() {
                let degrees = |aim: Option<[f64; 2]>| {
                    aim.map(|aim| aim.map(|one| (one.to_degrees() * 10.0).round() / 10.0))
                };
                let _ = says.publish_json(monotonic_us(), &serde_json::json!({
                    "play": play_file.as_deref().and_then(|file| std::fs::read_to_string(file).ok()).map(|play| play.trim().to_owned()),
                    "pictures": sent, "first_out_us": first_out, "start_deg": degrees(start), "aim_deg": degrees(last),
                    "beyond": (hangs * 1000.0).round() / 1000.0, "joints_old_ms": old, "cost_ms": cost.as_millis() as u64,
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const FILM: [usize; 2] = [2088, 876];
    const WINDOW: [usize; 2] = [1280, 720];
    const COUNT: f64 = TAU / 4_096.0;

    /// A film's picture, dark, with a bright mark every 200 pixels, each of a brightness of its own.
    fn marks() -> (Vec<u8>, Vec<[f64; 2]>) {
        let (mut pixels, mut at) = ([40u8, 128, 128].repeat(FILM[0] * FILM[1]), Vec::new());
        for x in (100..FILM[0] - 20).step_by(200) {
            for y in (100..FILM[1] - 20).step_by(200) {
                for row in y..y + 16 {
                    for column in x..x + 16 {
                        pixels[(row * FILM[0] + column) * 3] = 230;
                    }
                }
                at.push([x as f64 + 7.5, y as f64 + 7.5]);
            }
        }
        (pack(&pixels, FILM, 95), at)
    }

    /// Where the bright marks stand in a window's JPEG: the middle of each.
    fn found(jpeg: &[u8]) -> Vec<[f64; 2]> {
        let (pixels, size) = cut(jpeg, WINDOW, |_| [0, 0]);
        assert_eq!(size, WINDOW);
        let bright = |x: usize, y: usize| pixels[(y * WINDOW[0] + x) * 3] > 150;
        let (mut taken, mut marks) = (vec![false; WINDOW[0] * WINDOW[1]], Vec::new());
        for y in 0..WINDOW[1] {
            for x in 0..WINDOW[0] {
                if !bright(x, y) || taken[y * WINDOW[0] + x] {
                    continue;
                }
                let (mut sum, mut count) = ([0.0; 2], 0.0);
                for row in y..(y + 20).min(WINDOW[1]) {
                    for column in x.saturating_sub(4)..(x + 20).min(WINDOW[0]) {
                        if bright(column, row) {
                            taken[row * WINDOW[0] + column] = true;
                            sum = [sum[0] + column as f64, sum[1] + row as f64];
                            count += 1.0;
                        }
                    }
                }
                // One the rim cuts through has its middle elsewhere.
                if count > 230.0 {
                    marks.push(sum.map(|sum| sum / count));
                }
            }
        }
        marks
    }

    fn joints(yaw: f64, pitch: f64, speeds: [f64; 2]) -> JointState {
        JointState {
            name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
                .map(str::to_owned)
                .to_vec(),
            position: vec![yaw, 0.3, 0.2, 0.0, pitch],
            velocity: vec![speeds[0], 0.0, 0.0, 0.0, speeds[1]],
            effort: vec![],
            commanded: vec![],
        }
    }

    /// The head's way at a speed (counts a second), there and back, eased by six times its speed a second squared as the body does; aim and speed at a moment.
    fn way(speed: f64, far: f64, at_s: f64) -> (f64, f64) {
        let ease = 6.0 * speed;
        let up = speed / ease;
        let whole = far / speed + up;
        let one = |t: f64| {
            let t = t.clamp(0.0, whole);
            if t < up {
                (ease * t * t / 2.0, ease * t)
            } else if t < whole - up {
                (speed * (t - up / 2.0), speed)
            } else {
                (far - ease * (whole - t).powi(2) / 2.0, ease * (whole - t))
            }
        };
        let there = 1.0 + whole + 1.0;
        if at_s < there {
            one(at_s - 1.0)
        } else {
            let (at, speed) = one(at_s - there);
            (far - at, -speed)
        }
    }

    #[test]
    fn what_stands_still_in_the_film_stands_still_in_the_room() {
        let (film, truth) = marks();
        // The mark's place in the room, by the eyes' own reckoning: where it is in the picture, less how far the turn has moved it.
        let place = |mark: [f64; 2], start: [f64; 2], now: [f64; 2]| -> [f64; 2] {
            let moved = picture_moved(start, now);
            std::array::from_fn(|axis| {
                mark[axis] - f64::from(moved[axis]) * WINDOW[axis] as f64
                    + (FILM[axis] - WINDOW[axis]) as f64 / 2.0
            })
        };
        for (speed, far, down) in [
            (100.0, 200.0, 40.0),
            (300.0, 380.0, 100.0),
            (800.0, 380.0, 100.0),
            (800.0, -380.0, -100.0),
        ] {
            let (mut rest, mut turning, mut plain, mut seen) = (0.0f64, 0.0f64, 0.0f64, 0);
            let share = down / far;
            let aim_of = |at_s: f64| {
                let (at, speed) = way(speed, f64::abs(far), at_s);
                let (at, speed) = (
                    at * f64::signum(far) * COUNT,
                    speed * f64::signum(far) * COUNT,
                );
                ([at, at * share], [speed, speed * share])
            };
            let start = [0.0, 0.3 - 0.2];
            // Fifteen pictures a second, the joints every 80 ms, read some 20 ms before they are told.
            for picture in 0..150 {
                let now_ms = 40 + picture * 1000 / 15;
                let read_ms = (now_ms - 20) / 80 * 80;
                let (was, speeds) = aim_of(read_ms as f64 / 1000.0);
                // The servo's own steps.
                let was = was.map(|at| (at / COUNT).round() * COUNT);
                let word = joints(was[0], was[1], speeds);
                let (reckoned, _) = aim_now(&word, read_ms, now_ms).unwrap();
                let (is, speeds) = aim_of(now_ms as f64 / 1000.0);
                let is = [is[0], is[1] + 0.1];
                let (pixels, size) =
                    cut(&film, WINDOW, |film| corner(film, WINDOW, start, reckoned));
                assert_eq!(size, FILM);
                for mark in found(&pack(&pixels, WINDOW, 85)) {
                    let at = place(mark, start, is);
                    let off = truth
                        .iter()
                        .map(|one| (one[0] - at[0]).hypot(one[1] - at[1]))
                        .fold(f64::MAX, f64::min);
                    if speeds[0] == 0.0 && aim_of(read_ms as f64 / 1000.0).1[0] == 0.0 {
                        rest = rest.max(off)
                    } else {
                        turning = turning.max(off)
                    }
                    seen += 1;
                }
                let moved = picture_moved([was[0], was[1] + 0.1], is);
                plain = plain.max((f64::from(moved[0]) * WINDOW[0] as f64).abs());
            }
            println!(
                "{speed} counts a second, {far} far: at rest {rest:.1} pixels off, turning {turning:.1} (by the place alone {plain:.1}); {seen} marks"
            );
            assert!(seen > 1000 && rest <= 2.0 && turning <= 10.0);
        }
    }

    #[test]
    fn beyond_the_rim_it_goes_on_into_grey() {
        let (film, _) = marks();
        let far = [900.0 * COUNT, 0.0];
        let at = corner(FILM, WINDOW, [0.0; 2], far);
        assert_eq!(at, [404 + 758, 78]);
        let (pixels, _) = cut(&film, WINDOW, |film| corner(film, WINDOW, [0.0; 2], far));
        let on = FILM[0] - at[0] as usize;
        let last = |x: usize| pixels[(300 * WINDOW[0] + x) * 3];
        assert!(last(on + 5).abs_diff(40) < 6 && last(WINDOW[0] - 1) == last(on + 5));
        assert!((beyond(FILM, WINDOW, at) - (1.0 - on as f64 / 1280.0)).abs() < 1e-9);
        assert_eq!(beyond(FILM, WINDOW, [404, 78]), 0.0);
        // Nothing of it in view, to either side, above and below.
        for (x, y) in [(4000, 0), (-4000, 0), (0, 4000), (0, -4000)] {
            assert_eq!(beyond(FILM, WINDOW, [x, y]), 1.0);
            assert_eq!(
                pack(&cut(&film, WINDOW, |_| [x, y]).0, WINDOW, 85)[..2],
                [0xff, 0xd8]
            );
        }
    }

    #[test]
    fn a_camera_s_rest_keeps_the_film_s_middle_and_another_play_takes_a_new_one() {
        let (at, keep) = start_aim("", "one", [0.5, 0.1]);
        assert_eq!(at, [0.5, 0.1]);
        let kept = keep.unwrap();
        assert_eq!(start_aim(&kept, "one", [0.9, 0.0]), ([0.5, 0.1], None));
        assert_eq!(start_aim(&kept, "two", [0.9, 0.0]).0, [0.9, 0.0]);
        assert_eq!(start_aim("{", "one", [0.9, 0.0]).0, [0.9, 0.0]);
    }

    #[test]
    fn an_old_word_on_the_joints_is_not_carried_on() {
        let word = joints(0.1, 0.0, [1.0, 0.0]);
        assert!((aim_now(&word, 1000, 1100).unwrap().0[0] - 0.2).abs() < 1e-9);
        assert_eq!(
            aim_now(&word, 1000, 1301).unwrap(),
            ([0.1, aim(&word).unwrap()[1]], 301)
        );
        assert_eq!(
            aim_now(&joints(0.1, 0.0, [STILL * 0.9, 0.0]), 1000, 1100)
                .unwrap()
                .0[0],
            0.1
        );
    }

    #[test]
    fn only_whole_pictures_and_the_newest_of_them() {
        let mut came = [&b"x\xff\xd8a\xff\xd9\xff\xd8bc\xff\xd9\xff\xd8d"[..]].concat();
        assert_eq!(pictures(&mut came).unwrap(), b"\xff\xd8bc\xff\xd9");
        assert_eq!(came, b"\xff\xd8d");
        assert_eq!(pictures(&mut came), None);
        came.extend(b"\xff\xd9");
        assert_eq!(pictures(&mut came).unwrap(), b"\xff\xd8d\xff\xd9");
        let words = [
            "--codec",
            "mjpeg",
            "--width",
            "1280",
            "--height",
            "720",
            "--framerate",
            "15",
        ]
        .map(str::to_owned);
        assert_eq!(asked(&words), Some(([1280, 720], 15.0)));
        assert_eq!(size_of("2088x876"), Some(FILM));
    }
}
