//! For one test alone, never to be joined: the memory's own meaning model over lines of text.
//!
//!     exam_embed MODEL_DIR MODEL_SHA256 TOKENIZER_SHA256 < texts (a JSON string a line) > vectors (a JSON list a line)
use pai_memory::semantic::local::Model;
use std::io::{BufRead as _, BufWriter, Write as _};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [dir, model, tokenizer] = given.as_slice() else {
        return Err("exam_embed MODEL_DIR MODEL_SHA256 TOKENIZER_SHA256".into());
    };
    let model = Model::open(std::path::Path::new(dir), model, tokenizer)?;
    let mut out = BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let text: String = serde_json::from_str(&line?)?;
        let vector: Vec<String> = (model.embed(&text)?.iter())
            .map(|x| format!("{x:.4}"))
            .collect();
        writeln!(out, "[{}]", vector.join(","))?;
    }
    out.flush()?;
    Ok(())
}
