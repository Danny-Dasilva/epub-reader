use reader_tts::g2p_context::ContextG2p;
use serde_json::{Value,json};
fn main() -> Result<(),Box<dyn std::error::Error>> {
 let args:Vec<_>=std::env::args().collect();let mut model=ContextG2p::load(&args[1])?;
 let cases:Vec<Vec<String>>=serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
 let mut out:Vec<Value>=Vec::new();
 for c in cases {let text=&c[1];let item=match model.phrase_words(text){Ok(piece)=>{let words:Vec<_>=piece.words.iter().map(|w| json!({"source":&text[w.source.clone()],"source_bytes":[w.source.start,w.source.end],"phonemes":&piece.phonemes[w.phonemes.clone()]})).collect();json!({"category":c[0],"text":text,"phonemes":piece.phonemes,"words":words})},Err(e)=>json!({"category":c[0],"text":text,"error":e.to_string()})};out.push(item);}
 println!("{}",serde_json::to_string_pretty(&out)?);Ok(())}
