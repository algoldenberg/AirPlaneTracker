#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod canvas;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod core;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod dock;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod flap;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod logo;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod names;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod pixel;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod sound;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod view;

#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod platform;
#[cfg(windows)]
#[path = "win.rs"]
mod platform;

#[cfg(any(windows, target_os = "macos"))]
fn main() {
    platform::run();
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("Поддерживаются только Windows и macOS");
}

/// Кадры обоих стилей в файлы: `FRAMES=папка cargo test --release frames`.
#[cfg(test)]
mod frames {
    use crate::{core::*, view::*};

    #[test]
    fn frames() {
        let Ok(dir) = std::env::var("FRAMES") else { return };
        let live = std::fs::read(format!("{dir}/live.json")).unwrap();
        let scale: f32 = std::env::var("SCALE").map_or(1.0, |s| s.parse().unwrap());
        for (name, theme) in [("flap", Theme::Flap), ("pixel", Theme::Pixel)] {
            let mut v = View::new(theme);
            v.volume = Some(1.0);
            let rate = if theme == Theme::Flap { crate::sound::FLAP_RATE } else { crate::sound::RATE } as usize;
            let mut track = vec![0i16; 8 * rate];
            let a = v.deck.current(1000);
            v.apply(a, 1000);
            let mut now = 1000;
            let mut n = 0;
            while now < 9000 {
                match now {
                    3000 => { let f = parse(&live).unwrap(); let a = v.deck.poll(f, now, false); v.apply(a, now); }
                    3040 => if let Some(c) = v.wants_logo() { v.set_logo(&c, std::fs::read(format!("{dir}/{c}.png")).ok()); }
                    4920 => v.hover(true, now),
                    5000 => { v.click(150.0, 60.0, now); }
                    7800 => { v.click(150.0, 60.0, now); }
                    _ => {}
                }
                v.step(now, scale);
                if let Some((s, _)) = v.sound.take() {
                    // Как в программе: новый звук обрывает прежний
                    let at = (now - 1000) as usize * rate / 1000;
                    for (i, d) in track[at..].iter_mut().enumerate() { *d = s.get(i).copied().unwrap_or(0); }
                }
                let c = &v.canvas;
                let mut b: Vec<u8> = Vec::new();
                for x in [c.w as u32, c.h as u32] { b.extend(x.to_le_bytes()); }
                for p in &c.px { b.extend(p.to_le_bytes()); }
                std::fs::write(format!("{dir}/{name}_{n:03}.raw"), b).unwrap();
                now += 40;
                n += 1;
            }
            std::fs::write(format!("{dir}/{name}.wav"), crate::sound::wav(&track, rate as u32)).unwrap();
        }
    }
}
