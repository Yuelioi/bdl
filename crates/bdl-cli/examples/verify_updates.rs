//! Validate update packages with the same public key and verifier as the app.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use minisign_verify::{PublicKey, Signature};
use std::{env, fs, path::PathBuf};

fn main() -> Result<()> {
    let config: serde_json::Value = serde_json::from_str(include_str!(
        "../../../apps/desktop/src-tauri/tauri.conf.json"
    ))?;
    let encoded = config["plugins"]["updater"]["pubkey"]
        .as_str()
        .context("missing updater public key")?;
    let key = PublicKey::decode(&String::from_utf8(STANDARD.decode(encoded.trim())?)?)?;
    let version = format!("\tversion:{}", env!("CARGO_PKG_VERSION"));
    let paths = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    ensure!(!paths.is_empty(), "expected one or more update packages");
    for path in paths {
        let mut sidecar = path.as_os_str().to_owned();
        sidecar.push(".sig");
        let encoded = fs::read_to_string(sidecar)?;
        let signature = Signature::decode(&String::from_utf8(STANDARD.decode(encoded.trim())?)?)?;
        key.verify(&fs::read(&path)?, &signature, true)
            .with_context(|| format!("invalid signature for {}", path.display()))?;
        ensure!(
            signature.trusted_comment().ends_with(&version),
            "incorrect signed version for {}",
            path.display()
        );
        println!("Verified {}", path.display());
    }
    Ok(())
}
