//! For each question of `make.py`'s list, at which place among the kept lines the one that was meant stands, by `pai-memory`'s own model and
//! the likeness it goes by (the cosine). Copy it to `os/crates/memory/examples/`, then
//! `cargo run --release -p pai-memory --example likest -- MODEL_FOLDER LIST.json`. It opens no memory and writes none.
use pai_memory::semantic::local::Model;
use serde_json::Value;
use std::{collections::HashMap, path::Path, time::Instant};

/// The product's own pins (`deploy/product/models.json`).
const MODEL: &str = "6fd5d72fe4589f189f8ebc006442dbb529bb7ce38f8082112682524616046452";
const TOKENIZER: &str = "be50c3628f2bf5bb5e3a7f17b1f74611b2561a3a27eeab05e5aa30f411572037";

fn unit(vector: Vec<f32>) -> Vec<f32> {
    let long = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
    vector.into_iter().map(|x| x / long).collect()
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model = Model::open(Path::new(&args[0]), MODEL, TOKENIZER)?;
    let list = std::fs::read_to_string(&args[1]).map_err(|error| error.to_string())?;
    let list: Value = serde_json::from_str(&list).map_err(|error| error.to_string())?;
    let lines = |of: &str| -> Vec<String> {
        let all = list[of].as_array().unwrap().iter();
        all.map(|line| line.as_str().unwrap().to_owned()).collect()
    };
    let (small, large) = (lines("small"), lines("large"));
    let mut known: HashMap<String, Vec<f32>> = HashMap::new();
    for line in small.iter().chain(&large) {
        if !known.contains_key(line) {
            known.insert(line.clone(), unit(model.embed(line)?));
        }
    }
    let mut took = Vec::new();
    for ask in list["asks"].as_array().unwrap() {
        let word = |of: &str| ask[of].as_str().unwrap();
        let began = Instant::now();
        let asked = unit(model.embed(word("ask"))?);
        took.push(began.elapsed().as_micros());
        let like = |line: &String| known[line].iter().zip(&asked).map(|(a, b)| a * b).sum::<f32>();
        let among = if word("kind") == "old" { &large } else { &small };
        let right = like(&word("right").to_owned());
        let place = 1 + among.iter().filter(|line| like(line) > right).count();
        let mut best: Vec<&String> = among.iter().collect();
        best.sort_by(|a, b| like(b).total_cmp(&like(a)));
        println!("{}\t{place}\t{right:.2}\t{}\t{}\t{}", word("kind"), word("ask"), word("right"), best[..3].iter().map(|x| x.as_str()).collect::<Vec<_>>().join(" / "));
    }
    took.sort_unstable();
    eprintln!("a question's vector: {} us in the middle, {} at the most", took[took.len() / 2], took[took.len() - 1]);
    Ok(())
}
