//! Cache a whisper.cpp representation next to existing catalogue weights, one tensor at a time.
use candle_core::{safetensors::MmapedSafetensors, DType, Device};
use safetensors::tensor::View;
use std::{
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub(crate) fn service_model(
    root: &Path,
    chosen: &str,
    device: super::SpeechDevice,
) -> Option<(&'static str, PathBuf)> {
    let id = super::speech_choice::choose_speech(root, chosen, device)?;
    let size = id.strip_prefix("whisper-")?;
    let dir = root.join(id);
    let path = if id.ends_with("-q5") {
        let file = dir.join(super::entry(id)?.files.first()?.name);
        if !file.is_file() {
            return None;
        }
        file
    } else {
        dir.join(format!("ggml-{size}.bin"))
    };
    Some((id, path))
}

#[test]
fn service_uses_catalogue_weights_and_leaves_other_engines_in_process() {
    let root = tempfile::tempdir().unwrap();
    for model in super::CATALOG
        .iter()
        .filter(|e| e.kind == super::Kind::Speech)
    {
        let dir = root.path().join(model.id);
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join(".complete"), []).unwrap();
        let select = || service_model(root.path(), model.id, super::SpeechDevice::Cpu);
        if model.id.ends_with("-int8") {
            assert!(select().is_none());
        } else if model.id.ends_with("-q5") {
            assert!(select().is_none());
            let file = dir.join("model.bin");
            std::fs::write(&file, []).unwrap();
            assert_eq!(select(), Some((model.id, file)));
        } else {
            let size = model.id.strip_prefix("whisper-").unwrap();
            assert_eq!(
                select(),
                Some((model.id, dir.join(format!("ggml-{size}.bin"))))
            );
        }
    }
}

fn name(key: &str) -> String {
    let mut name = key.trim_start_matches("model.").to_string();
    for (from, to) in [
        (".layers.", ".blocks."),
        ("self_attn_layer_norm", "attn_ln"),
        ("encoder_attn_layer_norm", "cross_attn_ln"),
        ("self_attn.", "attn."),
        ("encoder_attn.", "cross_attn."),
        (".q_proj.", ".query."),
        (".k_proj.", ".key."),
        (".v_proj.", ".value."),
        (".out_proj.", ".out."),
        (".fc1.", ".mlp.0."),
        (".fc2.", ".mlp.2."),
        ("final_layer_norm", "mlp_ln"),
        ("encoder.layer_norm", "encoder.ln_post"),
        ("decoder.layer_norm", "decoder.ln"),
        ("embed_tokens", "token_embedding"),
        ("embed_positions.weight", "positional_embedding"),
    ] {
        name = name.replace(from, to);
    }
    name
}
fn integer(w: &mut impl Write, x: usize) -> Result<()> {
    w.write_all(&u32::try_from(x)?.to_le_bytes())?;
    Ok(())
}
fn vocabulary(w: &mut impl Write, dir: &Path) -> Result<()> {
    // Reverse the byte-level BPE alphabet: control bytes occupy code points from U+0100.
    let mut bytes = [0u8; 324];
    let mut escape = 256;
    for b in 0u8..=255 {
        let i = if matches!(b,33..=126|161..=172|174..=255) {
            b as usize
        } else {
            escape += 1;
            escape - 1
        };
        bytes[i] = b;
    }
    let tokenizer = tokenizers::Tokenizer::from_file(dir.join("tokenizer.json"))?;
    let mut vocab: Vec<_> = tokenizer.get_vocab(false).into_iter().collect();
    vocab.sort_unstable_by_key(|(_, id)| *id);
    integer(w, vocab.len())?;
    for (token, _) in vocab {
        integer(w, token.chars().count())?;
        for ch in token.chars() {
            w.write_all(&[*bytes.get(ch as usize).ok_or("invalid alphabet")?])?;
        }
    }
    Ok(())
}
pub(crate) fn prepare(dest: &Path) -> Result<()> {
    if dest.is_file() {
        return Ok(());
    }
    let dir = dest.parent().ok_or("model directory")?;
    let c: candle_transformers::models::whisper::Config =
        serde_json::from_slice(&std::fs::read(dir.join("config.json"))?)?;
    if !matches!(c.num_mel_bins, 80 | 128) {
        return Err("unsupported mel filters".into());
    }
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    let mut w = BufWriter::new(&mut file);
    for x in [
        0x67676d6c,
        c.vocab_size,
        c.max_source_positions,
        c.d_model,
        c.encoder_attention_heads,
        c.encoder_layers,
        c.max_target_positions,
        c.d_model,
        c.decoder_attention_heads,
        c.decoder_layers,
        c.num_mel_bins,
        1,
        c.num_mel_bins,
        201,
    ] {
        integer(&mut w, x)?;
    }
    for v in super::speech::mel_filters(c.num_mel_bins) {
        w.write_all(&v.to_le_bytes())?;
    }
    vocabulary(&mut w, dir)?;
    // SAFETY: the model downloader publishes immutable weights by rename, as in load_speech.
    let weights = unsafe { MmapedSafetensors::new(dir.join("model.safetensors"))? };
    for (key, tensor) in weights.tensors() {
        if key == "proj_out.weight" {
            continue;
        }
        let label = name(&key);
        let mut shape = tensor.shape().to_vec();
        let half = shape.len() > 1 && !label.ends_with("positional_embedding");
        if matches!(label.as_str(), "encoder.conv1.bias" | "encoder.conv2.bias") {
            shape.push(1);
        }
        for n in [shape.len(), label.len(), half as usize]
            .into_iter()
            .chain(shape.into_iter().rev())
        {
            integer(&mut w, n)?;
        }
        w.write_all(label.as_bytes())?;
        let dtype = if half { DType::F16 } else { DType::F32 };
        if tensor.dtype() == dtype.into() {
            w.write_all(tensor.data())?;
        } else {
            let converted = weights.load(&key, &Device::Cpu)?.to_dtype(dtype)?;
            w.write_all(&converted.data())?;
        }
    }
    w.flush()?;
    drop(w);
    file.persist_noclobber(dest)?;
    Ok(())
}
#[test]
fn maps_attention_and_position_weights() {
    assert_eq!(
        name("model.decoder.layers.1.encoder_attn.k_proj.weight"),
        "decoder.blocks.1.cross_attn.key.weight"
    );
    assert_eq!(
        name("model.encoder.embed_positions.weight"),
        "encoder.positional_embedding"
    );
}
