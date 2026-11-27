//! Game textures (DDS/TGA) -> PNG, cached in memory and on disk.
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct ImageCache { mem: Mutex<HashMap<String, Arc<Vec<u8>>>>, disk: PathBuf }

impl ImageCache {
    pub fn new(disk: PathBuf) -> Self { let _ = std::fs::create_dir_all(&disk); ImageCache { mem: Mutex::new(HashMap::new()), disk } }

    /// PNG bytes of a texture file
    pub fn get(&self, src: &Path) -> Result<Arc<Vec<u8>>, String> {
        let mk = src.display().to_string();
        let rel = mk.replace('\\', "/");
        if let Some(v) = self.mem.lock().get(&mk) { return Ok(v.clone()); }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new(); mk.hash(&mut h);
        let disk_name = format!("v2_{:016x}_{}.png", h.finish(), rel.rsplit('/').next().unwrap_or("x"));
        let dp = self.disk.join(&disk_name);
        let fresh = match (std::fs::metadata(&dp).and_then(|m| m.modified()), std::fs::metadata(&src).and_then(|m| m.modified())) { (Ok(a), Ok(b)) => a >= b, _ => false };
        let bytes = if fresh { std::fs::read(&dp).map_err(|e| e.to_string())? } else {
            let png = to_png(&src)?; let _ = std::fs::write(&dp, &png); png
        };
        let a = Arc::new(bytes);
        let mut m = self.mem.lock();
        if m.len() > 6000 { m.clear(); }
        m.insert(mk, a.clone());
        Ok(a)
    }
}

pub fn decode(src: &Path) -> Result<image::RgbaImage, String> {
    let ext = src.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if ext == "dds" {
        let f = std::fs::File::open(src).map_err(|e| e.to_string())?;
        let dds = image_dds::ddsfile::Dds::read(std::io::BufReader::new(f)).map_err(|e| e.to_string())?;
        image_dds::image_from_dds(&dds, 0).map_err(|e| e.to_string())
    } else {
        Ok(image::open(src).map_err(|e| e.to_string())?.to_rgba8())
    }
}

pub fn to_png(src: &Path) -> Result<Vec<u8>, String> {
    let mut img = decode(src)?;
    // map colormaps keep a city-light mask in alpha; the colour itself is opaque
    if src.to_string_lossy().contains("colormap") { for p in img.pixels_mut() { p[3] = 255; } }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out)
}
