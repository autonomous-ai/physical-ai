//! shape-time MODEL.onnx D0xD1[xD2..] [...]: load each model with its input shape, time one call.
//! The models are run in turn, many rounds, so both see the same machine. Prints the median and the 10th/90th.
use std::time::Instant;
use tract_onnx::prelude::*;

fn main() -> TractResult<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut plans = Vec::new();
    for pair in args.chunks(2) {
        let shape: Vec<usize> = pair[1].split('x').map(|d| d.parse().unwrap()).collect();
        let dims: TVec<TDim> = shape.iter().map(|d| (*d as i64).to_dim()).collect();
        let plan = tract_onnx::onnx()
            .with_ignore_value_info(true)
            .with_ignore_output_shapes(true)
            .model_for_path(&pair[0])?
            .with_input_fact(0, f32::fact(&dims).into())?
            .into_optimized()?
            .into_runnable()?;
        let n: usize = shape.iter().product();
        let data: Vec<f32> = (0..n).map(|i| ((i * 7919 % 1009) as f32 / 1009.0 - 0.5) * 2.0).collect();
        plans.push((pair[0].clone(), plan, Tensor::from_shape(&shape, &data)?, Vec::new()));
    }
    for round in 0..320 {
        for (_, plan, input, times) in plans.iter_mut() {
            let began = Instant::now();
            plan.run(tvec!(input.clone().into()))?;
            if round >= 20 {
                times.push(began.elapsed().as_secs_f64() * 1e6);
            }
        }
    }
    for (name, _, _, times) in plans.iter_mut() {
        times.sort_by(|a, b| a.total_cmp(b));
        let at = |q: usize| times[times.len() * q / 100];
        println!("{name}: median {:.1} us, 10th {:.1}, 90th {:.1}", at(50), at(10), at(90));
    }
    Ok(())
}
