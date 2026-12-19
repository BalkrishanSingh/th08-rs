//! Exports standalone images and ANM THTX sheets from `th08.dat` into `files/` and `images/` using `Overlay` keys.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use th08_formats::{anm, archive::Archive};

fn chunk_key(name: &str) -> String {
    let k = name.replace('\\', "/").to_ascii_lowercase();
    k.strip_prefix("data/").unwrap_or(&k).to_string()
}

fn safe_rel(name: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in Path::new(&name.replace('\\', "/")).components() {
        match c {
            Component::Normal(p) => out.push(p),
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    anyhow::ensure!(args.len() == 3, "usage: anmexport <th08.dat> <outdir>");
    let ar = Archive::from_bytes(std::fs::read(&args[1])?)?;
    let out = Path::new(&args[2]);
    std::fs::create_dir_all(out.join("files"))?;
    std::fs::create_dir_all(out.join("images"))?;

    let mut files_count = 0usize;
    let mut files_px = 0u64;
    let mut chunks: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut dupes = 0usize;

    for name in ar.names() {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".jpg") || lower.ends_with(".png") {
            let Some(rel) = safe_rel(&lower) else {
                eprintln!("warn: skipped unsafe path {name}");
                continue;
            };
            let bytes = ar.read(name)?;
            if let Ok(img) = image::load_from_memory(&bytes) {
                files_px += u64::from(img.width()) * u64::from(img.height());
            }
            let dest = out.join("files").join(rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(dest, bytes)?;
            files_count += 1;
        } else if lower.ends_with(".anm") {
            let bytes = ar.read(name)?;
            let parsed = anm::parse(&bytes)?;
            let textures = anm::textures(&bytes)?;
            for (c, t) in parsed.iter().zip(textures) {
                let Some(t) = t else {
                    continue;
                };
                if c.name.starts_with('@') || c.name.is_empty() {
                    continue;
                }
                let key = chunk_key(&c.name);
                if !(key.ends_with(".png") || key.ends_with(".jpg")) {
                    continue;
                }
                if let Some(&(ow, oh)) = chunks.get(&key) {
                    if (ow, oh) != (t.width, t.height) {
                        eprintln!(
                            "warn: {key} size conflict {ow}x{oh} vs {}x{} ({name})",
                            t.width, t.height
                        );
                    }
                    dupes += 1;
                    continue;
                }
                let Some(rel) = safe_rel(&key) else {
                    eprintln!("warn: skipped unsafe chunk key {key} ({name})");
                    continue;
                };
                let dest = out.join("images").join(rel);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                // Save ANM sheets losslessly as PNG; th08-rs decodes by content so `.jpg` keys still load.
                let img = image::RgbaImage::from_raw(t.width, t.height, t.rgba)
                    .ok_or_else(|| anyhow::anyhow!("{name}: bad THTX buffer for {key}"))?;
                img.save_with_format(&dest, image::ImageFormat::Png)?;
                chunks.insert(key, (t.width, t.height));
            }
        }
    }

    let chunks_px: u64 = chunks
        .values()
        .map(|&(w, h)| u64::from(w) * u64::from(h))
        .sum();
    println!(
        "files: {files_count} ({:.2} Mpx) | anm sheets: {} ({dupes} shared, {:.2} Mpx)",
        files_px as f64 / 1e6,
        chunks.len(),
        chunks_px as f64 / 1e6,
    );
    for (k, (w, h)) in &chunks {
        println!("  {w:>4}x{h:<4}  images/{k}");
    }
    Ok(())
}
