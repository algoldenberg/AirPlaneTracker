//! Логотипы авиакомпаний: качаются по коду ICAO, хранятся в папке кэша, в памяти - только текущий.

use crate::canvas::{premul, Canvas};
use std::path::PathBuf;

const SOURCE: &str = "https://raw.githubusercontent.com/Jxck-S/airline-logos/main";

/// Адреса, которые стоит попробовать по порядку. Код проверен в `valid`, в путь ничего лишнего не попадёт.
pub fn urls(code: &str) -> [String; 2] {
    let base = std::env::var("FLORENTIN_LOGOS").unwrap_or_else(|_| SOURCE.into());
    [format!("{base}/flightaware_logos/{code}.png"), format!("{base}/radarbox_logos/{code}.png")]
}

pub fn valid(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

fn dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let d = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Florentin Planes");
    #[cfg(target_os = "linux")]
    let d = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))?.join("florentin-planes");
    #[cfg(target_os = "macos")]
    let d = PathBuf::from(std::env::var_os("HOME")?).join("Library/Caches/Florentin Planes");
    Some(d.join("logos"))
}

pub fn cached(code: &str) -> Option<Vec<u8>> {
    std::fs::read(dir()?.join(format!("{code}.png"))).ok()
}

pub fn save(code: &str, png: &[u8]) {
    if let Some(d) = dir() {
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join(format!("{code}.png")), png);
    }
}

/// PNG -> картинка с обрезанными прозрачными полями.
pub fn decode(bytes: &[u8]) -> Option<Canvas> {
    let mut d = png::Decoder::new(bytes);
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().ok()?;
    if r.info().width > 1024 || r.info().height > 1024 { return None; }
    let mut buf = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut buf).ok()?;
    let (w, h, n) = (i.width as usize, i.height as usize, i.color_type.samples());
    let mut c = Canvas::new(w, h);
    let mut b = (w, h, 0, 0);
    for (k, p) in buf[..w * h * n].chunks_exact(n).enumerate() {
        let rgb = if n >= 3 { [p[0], p[1], p[2]] } else { [p[0]; 3] };
        let a = if n % 2 == 0 { p[n - 1] } else { 255 };
        c.px[k] = premul(0xFF00_0000 | (rgb[0] as u32) << 16 | (rgb[1] as u32) << 8 | rgb[2] as u32, a as f32 / 255.0);
        if a > 16 { b = (b.0.min(k % w), b.1.min(k / w), b.2.max(k % w + 1), b.3.max(k / w + 1)); }
    }
    if b.2 <= b.0 { return None; }
    let mut out = Canvas::new(b.2 - b.0, b.3 - b.1);
    for y in 0..out.h {
        for x in 0..out.w { out.px[y * out.w + x] = c.px[(y + b.1) * w + x + b.0]; }
    }
    Some(out)
}
