//! Native speech exports. Pin even the small vocabulary files so a decoder always matches its encoder.
use super::{Entry, Kind, ModelFile};

const fn whisper(path: &'static str, hash: &'static str, size: u64) -> ModelFile {
    ModelFile::weights("ggerganov/whisper.cpp", path, "model.bin", hash, size)
        .at("5359861c739e955e79d9a303bcbc70fb988958b1")
}

pub(super) const TURBO: Entry = Entry {
    id: "whisper-turbo-q5",
    name: "Whisper large-v3-turbo Q5",
    kind: Kind::Speech,
    size_mb: 574,
    note: "Fast with high accuracy.",
    llama: None,
    files: &[whisper(
        "ggml-large-v3-turbo-q5_0.bin",
        "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        574041195,
    )],
};
pub(super) const LARGE: Entry = Entry {
    id: "whisper-large-v3-q5",
    name: "Whisper large-v3 Q5",
    kind: Kind::Speech,
    size_mb: 1081,
    note: "Best Whisper accuracy, slowest on CPU.",
    llama: None,
    files: &[whisper(
        "ggml-large-v3-q5_0.bin",
        "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1",
        1081140203,
    )],
};
pub(super) const MEDIUM: Entry = Entry {
    id: "whisper-medium-q5",
    name: "Whisper medium Q5",
    kind: Kind::Speech,
    size_mb: 539,
    note: "More accurate than small, but slower.",
    llama: None,
    files: &[whisper(
        "ggml-medium-q5_0.bin",
        "19fea4b380c3a618ec4723c3eef2eb785ffba0d0538cf43f8f235e7b3b34220f",
        539212467,
    )],
};
pub(super) const SMALL: Entry = Entry {
    id: "whisper-small-q5",
    name: "Whisper small Q5",
    kind: Kind::Speech,
    size_mb: 190,
    note: "Compact and fast for clear speech.",
    llama: None,
    files: &[whisper(
        "ggml-small-q5_1.bin",
        "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
        190085487,
    )],
};

const fn parakeet(path: &'static str, hash: &'static str, size: u64) -> ModelFile {
    ModelFile::weights(
        "csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8",
        path,
        path,
        hash,
        size,
    )
    .at("47ae16ffe8296c615b38407145d645adf5f9e8c0")
}
pub(super) const PARAKEET: Entry = Entry {
    id: "parakeet-v3-int8",
    name: "NVIDIA Parakeet TDT 0.6B v3 INT8",
    kind: Kind::Speech,
    size_mb: 672,
    note: "Very fast on CPU, 25 European languages.",
    llama: None,
    files: &[
        parakeet(
            "encoder.int8.onnx",
            "269c3819b33395c9a85b68afa6378d76cb52ccb2f38cb9e657285c23e0a1ebe8",
            653312901,
        ),
        parakeet(
            "decoder.int8.onnx",
            "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
            11845274,
        ),
        parakeet(
            "joiner.int8.onnx",
            "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
            6355277,
        ),
        parakeet(
            "tokens.txt",
            "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
            93939,
        ),
    ],
};

const fn qwen(path: &'static str, name: &'static str, hash: &'static str, size: u64) -> ModelFile {
    ModelFile::weights(
        "csukuangfj2/sherpa-onnx-qwen3-asr-0.6B-int8-2026-03-25",
        path,
        name,
        hash,
        size,
    )
    .at("68818b2313fe77bd06f6a7c5068ff3ef59d02b8a")
}
pub(super) const QWEN: Entry = Entry {
    id: "qwen3-asr-int8",
    name: "Qwen3-ASR 0.6B INT8",
    kind: Kind::Speech,
    size_mb: 987,
    note: "Slower multilingual alternative for noisy speech.",
    llama: None,
    files: &[
        qwen(
            "encoder.int8.onnx",
            "encoder.int8.onnx",
            "60748d3e6744a57c9c91e1b17424a6c2990567e8adceb0783940c03ed98fa9d9",
            182491662,
        ),
        qwen(
            "decoder.int8.onnx",
            "decoder.int8.onnx",
            "4f6885be5959ae26af3089d38ee7972c5fafbeeb1cf8d5e76eab6d8b61ca5771",
            755914231,
        ),
        qwen(
            "conv_frontend.onnx",
            "conv_frontend.onnx",
            "d22dc4423e0940e49884e903d2ea2f7e5567c14fc1aed97e4e26d6b8f208ef9e",
            44148281,
        ),
        qwen(
            "tokenizer/merges.txt",
            "merges.txt",
            "8831e4f1a044471340f7c0a83d7bd71306a5b867e95fd870f74d0c5308a904d5",
            1671853,
        ),
        qwen(
            "tokenizer/tokenizer_config.json",
            "tokenizer_config.json",
            "4942d005604266809309cabc9f4e9cb89ce855d59b14681fdc0e1cc62ea26c4c",
            12487,
        ),
        qwen(
            "tokenizer/vocab.json",
            "vocab.json",
            "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910",
            2776833,
        ),
    ],
};
