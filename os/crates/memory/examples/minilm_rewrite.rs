//! A measurement: the meaning model put in 8 bits in Rust, with turn end's own rewrite and the
//! word table besides, and what the making costs.
//!
//!   minilm_rewrite FP32.onnx OUT.onnx
use pai_turn_end::eight_bit::{per_column, rewrite};
use sha2::{Digest, Sha256};
use tract_onnx::pb::{AttributeProto, ModelProto, NodeProto, TensorProto, tensor_proto::DataType};
use tract_onnx::prelude::Framework;

fn status(key: &str) -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with(key)).unwrap();
    line.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024
}

fn tensor(name: String, dims: Vec<i64>, kind: DataType, raw_data: Vec<u8>) -> TensorProto {
    TensorProto { name, dims, data_type: kind as i32, raw_data, ..Default::default() }
}

/// Each word table that a Gather reads, stored as int8 with one scale per column and turned back
/// to floats only for the rows gathered.
fn tables(model: &mut ModelProto) -> usize {
    let graph = model.graph.as_mut().unwrap();
    let mut done = 0;
    let mut nodes = Vec::new();
    let mut added: Vec<TensorProto> = Vec::new();
    for mut node in std::mem::take(&mut graph.node) {
        let table = (node.op_type == "Gather")
            .then(|| graph.initializer.iter().position(|t| t.name == node.input[0]))
            .flatten()
            .filter(|&at| {
                let t = &graph.initializer[at];
                t.data_type == DataType::Float as i32 && t.dims.len() == 2 && t.dims[0] >= 16 && t.dims[1] >= 16
            });
        let Some(at) = table else {
            nodes.push(node);
            continue;
        };
        let t = &graph.initializer[at];
        let (rows, columns) = (t.dims[0] as usize, t.dims[1] as usize);
        let values: Vec<f32> = if t.raw_data.is_empty() {
            t.float_data.clone()
        } else {
            t.raw_data.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
        };
        let (levels, scales) = per_column(rows, columns, &values);
        let name = node.input[0].clone();
        let [int8, scale, zero, gathered] =
            ["levels", "scale", "zero", "gathered"].map(|end| format!("{name}_table_{done}_{end}"));
        added.push(tensor(int8.clone(), t.dims.clone(), DataType::Int8, levels.iter().map(|&x| x as u8).collect()));
        added.push(tensor(scale.clone(), vec![columns as i64], DataType::Float, scales.iter().flat_map(|x| x.to_le_bytes()).collect()));
        added.push(tensor(zero.clone(), vec![columns as i64], DataType::Int8, vec![0; columns]));
        let output = std::mem::replace(&mut node.output[0], gathered.clone());
        node.input[0] = int8;
        nodes.push(node);
        nodes.push(NodeProto {
            name: format!("{name}_table_{done}_back"),
            op_type: "DequantizeLinear".into(),
            input: vec![gathered, scale, zero],
            output: vec![output],
            attribute: vec![AttributeProto {
                name: "axis".into(),
                r#type: tract_onnx::pb::attribute_proto::AttributeType::Int as i32,
                i: 2,
                ..Default::default()
            }],
            ..Default::default()
        });
        done += 1;
    }
    graph.node = nodes;
    let read: std::collections::HashSet<String> = graph.node.iter().flat_map(|n| n.input.clone()).collect();
    graph.initializer.retain(|t| read.contains(&t.name));
    graph.initializer.extend(added);
    done
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (from, to) = (args.next().unwrap(), args.next().unwrap());
    let before = status("VmRSS");
    let began = std::time::Instant::now();
    let bytes = std::fs::read(from).unwrap();
    let mut model = tract_onnx::onnx().proto_model_for_read(&mut bytes.as_slice()).unwrap();
    drop(bytes);
    let summary = rewrite(&mut model, &[]).unwrap();
    let words = tables(&mut model);
    let made = prost::Message::encode_to_vec(&model);
    drop(model);
    let ms = began.elapsed().as_millis();
    let peak = status("VmHWM");
    let sha: String = Sha256::digest(&made).iter().map(|b| format!("{b:02x}")).collect();
    println!(
        "made {} bytes, sha256 {sha}; {} multiplications, {words} word tables; {ms} ms; peak {peak} MB (held {before} MB before)",
        made.len(),
        summary.multiplications
    );
    std::fs::write(to, made).unwrap();
}
