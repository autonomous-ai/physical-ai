//! Prints every look the whole-arm aim makes, and the frames of its move from the stand, with the
//! study's tipping and joint loads on its two mass cases. Usage: aimcheck LEAN_CAD LEAN_CAD_PLATE > out.json
use pai_body::aim::{self, Look, SHAPES, STOPS, STEP_MS};
use pai_lean::{Angles, Model};
use serde_json::json;

fn radians(c: [f64; 5]) -> [f64; 5] {
    c.map(|c| (c - 2048.0) * std::f64::consts::TAU / 4096.0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let models: Vec<Model> = args.iter().map(|p| Model::from_json(&std::fs::read_to_string(p).unwrap()).unwrap()).collect();
    let stand = SHAPES[0].1;
    let mut looks = Vec::new();
    for up in (-80..=70).step_by(10) {
        for across in (-180..180).step_by(15) {
            looks.push((format!("a{across}u{up}"), Look { across_deg: across as f64, up_deg: up as f64, close: false }));
        }
    }
    for across in (-90..=90).step_by(30) {
        looks.push((format!("close{across}"), Look { across_deg: across as f64, up_deg: -88.0, close: true }));
    }
    for (name, look) in aim::MOVES {
        looks.push((name.to_string(), look));
    }
    let dt = f64::from(STEP_MS) / 1000.0;
    let mut out = Vec::new();
    for (name, look) in looks {
        let a = aim::aim(look);
        let m = aim::frames(look, stand, STOPS);
        const ORDER: [usize; 5] = [4, 3, 0, 1, 2];
        let poses: Vec<[f64; 5]> = m.frames.iter().map(|f| {
            let mut c = stand.map(f64::from);
            for (k, slot) in ORDER.iter().enumerate() { c[*slot] += f64::from(f[k]); }
            c
        }).collect();
        let rad: Vec<[f64; 5]> = poses.iter().map(|c| radians(*c)).collect();
        let mut per_model = Vec::new();
        for model in &models {
            let (mut worst_clear, mut worst_frame) = (f64::INFINITY, 0usize);
            let mut peak = [0.0f64; 5];
            let mut hold = [0.0f64; 5];
            let mut acc_peak = [0.0f64; 5];
            let mut speed_peak = [0.0f64; 5];
            for i in 0..rad.len() {
                let prev = rad[i.saturating_sub(1)];
                let next = rad[(i + 1).min(rad.len() - 1)];
                let speed: [f64; 5] = std::array::from_fn(|j| (next[j] - prev[j]) / (2.0 * dt));
                let accel: [f64; 5] = std::array::from_fn(|j| (next[j] - 2.0 * rad[i][j] + prev[j]) / (dt * dt));
                let c = model.check_moving(Angles::new(rad[i]).unwrap(), speed, accel).unwrap();
                if c.clearance_m < worst_clear { worst_clear = c.clearance_m; worst_frame = i; }
                for j in 0..5 {
                    peak[j] = peak[j].max(c.torque_nm[j].abs());
                    acc_peak[j] = acc_peak[j].max(accel[j].abs());
                    speed_peak[j] = speed_peak[j].max(speed[j].abs());
                }
            }
            let s = model.check_moving(Angles::new(radians(a.counts.map(f64::from))).unwrap(), [0.0; 5], [0.0; 5]).unwrap();
            for j in 0..5 { hold[j] = s.torque_nm[j].abs(); }
            let st = model.check_pose(Angles::new(radians(a.counts.map(f64::from))).unwrap());
            per_model.push(json!({"kg": model.total_mass_kg(), "still_clear_mm": st.clearance_m * 1e3,
                "moving_clear_mm": worst_clear * 1e3, "moving_worst_frame": worst_frame,
                "hold_nm": hold, "peak_nm": peak, "peak_accel_rad_s2": acc_peak, "peak_speed_rad_s": speed_peak}));
        }
        out.push(json!({"name": name, "look": [look.across_deg, look.up_deg, look.close], "counts": a.counts,
            "off_deg": a.off_deg, "points": [a.across_deg, a.up_deg], "camera_mm": a.camera_mm,
            "frames": poses, "models": per_model}));
    }
    println!("{}", serde_json::to_string(&out).unwrap());
}
