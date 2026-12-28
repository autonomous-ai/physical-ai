//! The meaning model put in 8 bits, in memory, each time memory starts: from the pinned float
//! file, so no second model file is kept or published. The weight multiplications are turn end's
//! own rewrite ([`pai_turn_end::eight_bit`]); the word table a `Gather` reads is kept in 8 bits
//! too and turned back to floats only for the rows gathered. The same bytes on every machine.

use pai_turn_end::eight_bit::{per_column, rewrite};
use std::collections::HashSet;
use tract_onnx::pb::{
    AttributeProto, ModelProto, NodeProto, TensorProto, attribute_proto::AttributeType,
    tensor_proto::DataType,
};
use tract_onnx::prelude::Framework;

/// Tables with fewer rows or columns than this stay in floats, as turn end's weights do.
const MIN_SIDE: i64 = 16;

/// The model `float` is, in 8 bits, encoded.
pub(super) fn eight_bit(float: &[u8]) -> Result<Vec<u8>, String> {
    let mut model = tract_onnx::onnx()
        .proto_model_for_read(&mut &float[..])
        .map_err(|error| error.to_string())?;
    rewrite(&mut model, &[]).map_err(|error| error.to_string())?;
    tables(&mut model)?;
    Ok(prost::Message::encode_to_vec(&model))
}

/// Stores each word table a `Gather` reads as int8 with one scale per column.
fn tables(model: &mut ModelProto) -> Result<(), String> {
    let graph = model.graph.as_mut().ok_or("the model has no graph")?;
    let mut nodes = Vec::with_capacity(graph.node.len());
    let mut added: Vec<TensorProto> = Vec::new();
    for mut node in std::mem::take(&mut graph.node) {
        let table = (node.op_type == "Gather")
            .then(|| node.input.first())
            .flatten()
            .and_then(|name| graph.initializer.iter().find(|t| &t.name == name))
            .filter(|t| {
                t.data_type == DataType::Float as i32
                    && matches!(t.dims[..], [rows, columns] if rows >= MIN_SIDE && columns >= MIN_SIDE)
            });
        let Some(table) = table else {
            nodes.push(node);
            continue;
        };
        let (rows, columns) = (table.dims[0] as usize, table.dims[1] as usize);
        let values: Vec<f32> = if table.raw_data.is_empty() {
            table.float_data.clone()
        } else {
            (table.raw_data.chunks_exact(4))
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect()
        };
        if values.len() != rows * columns {
            return Err(format!("the table {} is not its own size", table.name));
        }
        let (levels, scales) = per_column(rows, columns, &values);
        let name = &node.input[0];
        let [int8, scale, zero, gathered] = ["levels", "scale", "zero", "gathered"]
            .map(|end| format!("{name}_table_{}_{end}", added.len()));
        let dims = table.dims.clone();
        added.push(tensor(
            &int8,
            dims,
            DataType::Int8,
            levels.iter().map(|&x| x as u8).collect(),
        ));
        added.push(tensor(
            &scale,
            vec![columns as i64],
            DataType::Float,
            scales.iter().flat_map(|x| x.to_le_bytes()).collect(),
        ));
        added.push(tensor(
            &zero,
            vec![columns as i64],
            DataType::Int8,
            vec![0; columns],
        ));
        let back = format!("{name}_table_{}_back", added.len());
        let output = std::mem::replace(
            node.output.first_mut().ok_or("a Gather with no output")?,
            gathered.clone(),
        );
        node.input[0] = int8;
        nodes.push(node);
        nodes.push(NodeProto {
            name: back,
            op_type: "DequantizeLinear".into(),
            input: vec![gathered, scale, zero],
            output: vec![output],
            attribute: vec![AttributeProto {
                name: "axis".into(),
                r#type: AttributeType::Int as i32,
                i: 2,
                ..Default::default()
            }],
            ..Default::default()
        });
    }
    graph.node = nodes;
    let read: HashSet<&str> = (graph.node.iter())
        .flat_map(|node| node.input.iter().map(String::as_str))
        .collect();
    let mut kept = std::mem::take(&mut graph.initializer);
    kept.retain(|t| read.contains(t.name.as_str()));
    kept.extend(added);
    graph.initializer = kept;
    Ok(())
}

fn tensor(name: &str, dims: Vec<i64>, kind: DataType, raw_data: Vec<u8>) -> TensorProto {
    TensorProto {
        name: name.into(),
        dims,
        data_type: kind as i32,
        raw_data,
        ..Default::default()
    }
}
