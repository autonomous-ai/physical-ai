use super::*;

/// Made-up numbers from -1 to 1, the same every run.
fn made(count: usize, mut seed: u64) -> Vec<f32> {
    (0..count)
        .map(|_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 40) as f32 / 8_388_608.0 - 1.0
        })
        .collect()
}

fn near(a: &[f32], b: &[f64]) {
    assert_eq!(a.len(), b.len());
    for (at, (a, b)) in a.iter().zip(b).enumerate() {
        assert!((f64::from(*a) - b).abs() < 1e-4, "at {at}: {a} against {b}");
    }
}

#[test]
fn a_matrix_product_is_the_plain_one_for_any_rows_and_a_short_last_block() {
    let (inputs, outputs, rows) = (48, 37, 7);
    let weights = made(inputs * outputs, 1);
    let bias = made(outputs, 2);
    let from = made(rows * inputs, 3);
    let dense = Dense::new(inputs, outputs, &weights, bias.clone());
    for relu in [false, true] {
        let mut to = vec![0.0; rows * outputs];
        dense.run(&from, &mut to, relu);
        let plain: Vec<f64> = (0..rows * outputs)
            .map(|at| {
                let (row, output) = (at / outputs, at % outputs);
                let sum = (0..inputs).fold(f64::from(bias[output]), |sum, input| {
                    sum + f64::from(from[row * inputs + input])
                        * f64::from(weights[output * inputs + input])
                });
                if relu { sum.max(0.0) } else { sum }
            })
            .collect();
        near(&to, &plain);
    }
}

#[test]
fn a_depthwise_step_is_the_plain_one_at_both_strides() {
    let (height, width, channels) = (6, 4, 32);
    let from = made(height * width * channels, 4);
    let weights = made(9 * channels, 5);
    let bias = made(channels, 6);
    for stride in [1, 2] {
        let before = 2 - stride;
        let (rows, columns) = (height / stride, width / stride);
        let mut to = vec![0.0; rows * columns * channels];
        depthwise(
            &pad(&from, height, width, channels, before),
            (rows, columns),
            stride,
            &weights,
            &bias,
            &mut to,
        );
        let plain: Vec<f64> = (0..to.len())
            .map(|at| {
                let (place, c) = (at / channels, at % channels);
                let (y, x) = (place / columns, place % columns);
                let mut sum = f64::from(bias[c]);
                for tap in 0..9 {
                    let row = (y * stride + tap / 3) as isize - before as isize;
                    let column = (x * stride + tap % 3) as isize - before as isize;
                    if (0..height as isize).contains(&row) && (0..width as isize).contains(&column)
                    {
                        let value = from[(row as usize * width + column as usize) * channels + c];
                        sum += f64::from(value) * f64::from(weights[tap * channels + c]);
                    }
                }
                sum.max(0.0)
            })
            .collect();
        near(&to, &plain);
    }
}

#[test]
fn a_graph_with_a_weight_missing_or_misshapen_is_refused() {
    assert!(Network::new(Vec::new()).is_err());
    let wrong = vec![(vec![1], vec![0.0]); TENSORS];
    assert!(Network::new(wrong).is_err());
}
