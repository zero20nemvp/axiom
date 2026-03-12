use std::path::Path;

use sha2::{Digest, Sha256};

const MODEL_URL: &str =
    "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf";

const MODEL_PATH: &str = "models/domain-derive.gguf";

// Declared checksum — pin the model to a specific version.
// Update this if you intentionally update the model.
const MODEL_SHA256: &str = "6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e";

fn main() {
    println!("cargo:rerun-if-changed={}", MODEL_PATH);
    println!("cargo:rerun-if-changed=build.rs");

    if !Path::new(MODEL_PATH).exists() {
        println!("cargo:warning=Model not found. Downloading...");
        std::fs::create_dir_all("models").unwrap();
        download_model();
    }

    verify_checksum();

    // Emit absolute model path for dev builds.
    // Release builds use include_bytes! in derive.rs instead.
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!(
        "cargo:rustc-env=MODEL_PATH={}/{}",
        manifest_dir, MODEL_PATH
    );
}

fn download_model() {
    use std::io::Write;

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .expect("Failed to create HTTP client");

    let mut response = client
        .get(MODEL_URL)
        .send()
        .expect("Failed to start model download");

    if !response.status().is_success() {
        panic!(
            "Model download failed with status {}. URL: {}",
            response.status(),
            MODEL_URL
        );
    }

    let mut file = std::fs::File::create(MODEL_PATH)
        .expect("Failed to create model file");

    let bytes_written = response
        .copy_to(&mut file)
        .expect("Failed to write model bytes");

    file.flush().expect("Failed to flush model file");

    println!(
        "cargo:warning=Model downloaded successfully ({} bytes)",
        bytes_written
    );
}

fn verify_checksum() {
    let bytes =
        std::fs::read(MODEL_PATH).expect("Failed to read model for verification");
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let hash = format!("{:x}", hasher.finalize());

    if MODEL_SHA256 == "REPLACE_WITH_ACTUAL_SHA256_AFTER_FIRST_DOWNLOAD" {
        println!("cargo:warning=Model SHA256: {}", hash);
        println!(
            "cargo:warning=Set MODEL_SHA256 in build.rs to lock this version"
        );
        return;
    }

    assert_eq!(
        hash, MODEL_SHA256,
        "Model checksum mismatch. Expected {} got {}. \
         Delete models/domain-derive.gguf and rebuild.",
        MODEL_SHA256, hash
    );
}
