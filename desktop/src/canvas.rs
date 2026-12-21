//! Маленький программный рисовальщик: одинаковая картинка на обеих системах, без GDI+ и CoreText.
//! Пиксель - 0xAARRGGBB с предумноженной альфой, координаты и размеры - в пикселях экрана.

#[derive(Default, Clone)]
pub struct Canvas { pub w: usize, pub h: usize, pub px: Vec<u32> }

fn mul(c: u32, a: u32) -> u32 {
    // a: 0..=256, по два канала сразу
    let rb = ((c & 0x00FF_00FF) * a) >> 8 & 0x00FF_00FF;
    let ag = ((c >> 8) & 0x00FF_00FF) * a & 0xFF00_FF00;
    rb | ag
}

pub fn over(dst: &mut u32, src: u32) {
    let a = src >> 24;
    *dst = if a == 255 { src } else { src + mul(*dst, 256 - a) };
}

/// Обычный цвет 0xAARRGGBB с покрытием 0..1 -> предумноженный.
pub fn premul(c: u32, cov: f32) -> u32 {
    let a = ((c >> 24) as f32 * cov.clamp(0.0, 1.0) + 0.5) as u32;
    let k = a + (a >> 7);
    mul(c & 0x00FF_FFFF, k) & 0x00FF_FFFF | a << 24
}

/// Яркость: 1.0 - без изменений.
pub fn shade(c: u32, k: f32) -> u32 {
    let f = |s: u32| (((c >> s & 0xFF) as f32 * k) as u32).min(c >> 24) << s;
    c & 0xFF00_0000 | f(16) | f(8) | f(0)
}

pub fn hash(mut x: u32) -> u32 {
    x = (x ^ x >> 16).wrapping_mul(0x45d9_f3b);
    x = (x ^ x >> 16).wrapping_mul(0x45d9_f3b);
    x ^ x >> 16
}

/// Расстояние до скруглённого прямоугольника (отрицательное - внутри).
pub fn sd_round(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let qx = (px - x - w / 2.0).abs() - w / 2.0 + r;
    let qy = (py - y - h / 2.0).abs() - h / 2.0 + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self { Canvas { w, h, px: vec![0; w * h] } }

    /// Смена размера без лишних выделений памяти; содержимое обнуляется.
    pub fn reset(&mut self, w: usize, h: usize) {
        (self.w, self.h) = (w, h);
        self.px.clear();
        self.px.resize(w * h, 0);
    }

    /// Для каждого пикселя области f(x, y) даёт предумноженный цвет.
    pub fn paint(&mut self, x: f32, y: f32, w: f32, h: f32, mut f: impl FnMut(f32, f32) -> u32) {
        let (x0, y0) = (x.floor().max(0.0) as usize, y.floor().max(0.0) as usize);
        let (x1, y1) = (((x + w).ceil().max(0.0) as usize).min(self.w), ((y + h).ceil().max(0.0) as usize).min(self.h));
        for j in y0..y1 {
            for i in x0..x1 {
                let c = f(i as f32 + 0.5, j as f32 + 0.5);
                if c != 0 { over(&mut self.px[j * self.w + i], c); }
            }
        }
    }

    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        self.round_with(x, y, w, h, r, |_, _| c);
    }

    pub fn round_with(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: impl Fn(f32, f32) -> u32) {
        self.paint(x, y, w, h, |px, py| {
            let cov = 0.5 - sd_round(px, py, x, y, w, h, r);
            if cov <= 0.0 { 0 } else { premul(c(px, py), cov) }
        });
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, c: u32) {
        let r = width / 2.0;
        let (dx, dy) = (x2 - x1, y2 - y1);
        let len = (dx * dx + dy * dy).max(1e-6);
        self.paint(x1.min(x2) - r - 1.0, y1.min(y2) - r - 1.0, dx.abs() + width + 2.0, dy.abs() + width + 2.0, |px, py| {
            let t = (((px - x1) * dx + (py - y1) * dy) / len).clamp(0.0, 1.0);
            let d = (px - x1 - t * dx).hypot(py - y1 - t * dy) - r;
            if d >= 0.5 { 0 } else { premul(c, 0.5 - d) }
        });
    }

    pub fn poly(&mut self, pts: &[(f32, f32)], c: u32) {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in pts { b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)); }
        let inside = |x: f32, y: f32| {
            let mut r = false;
            let mut a = pts[pts.len() - 1];
            for &p in pts {
                if (p.1 > y) != (a.1 > y) && x < (a.0 - p.0) * (y - p.1) / (a.1 - p.1) + p.0 { r = !r; }
                a = p;
            }
            r
        };
        self.paint(b.0, b.1, b.2 - b.0, b.3 - b.1, |x, y| {
            let n = (0..16).filter(|i| inside(x - 0.375 + (i % 4) as f32 * 0.25, y - 0.375 + (i / 4) as f32 * 0.25)).count();
            if n == 0 { 0 } else { premul(c, n as f32 / 16.0) }
        });
    }

    pub fn blit(&mut self, src: &Canvas, x: i32, y: i32) {
        self.blit_rows(src, x, y, 0, src.h, src.h as f32, 1.0);
    }

    /// Строки src [from, to) сжимаются по вертикали в `height` пикселей и ложатся начиная с y.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_rows(&mut self, src: &Canvas, x: i32, y: i32, from: usize, to: usize, height: f32, light: f32) {
        let n = height.round() as i32;
        let step = (to - from) as f32 / height.max(1.0);
        for j in 0..n {
            let dy = y + j;
            if dy < 0 || dy as usize >= self.h { continue; }
            let sy = (from + ((j as f32 + 0.5) * step) as usize).min(to - 1);
            for i in 0..src.w as i32 {
                let dx = x + i;
                if dx < 0 || dx as usize >= self.w { continue; }
                let mut c = src.px[sy * src.w + i as usize];
                if c == 0 { continue; }
                if light != 1.0 { c = shade(c, light); }
                over(&mut self.px[dy as usize * self.w + dx as usize], c);
            }
        }
    }

    /// Увеличение в z раз крупными точками; сглаживается только стык, если он пришёлся на середину пикселя.
    pub fn enlarge(&mut self, src: &Canvas, z: f32) {
        // Для каждого пикселя: исходная точка, следующая и доля следующей (0..=256)
        let axis = |n: usize, len: usize| -> Vec<(usize, usize, u32)> {
            (0..n).map(|i| {
                let (a, b) = (i as f32 / z, (i + 1) as f32 / z);
                let j = a.floor();
                let part = ((b - j - 1.0).max(0.0) * z * 256.0 + 0.5) as u32;
                ((j as usize).min(len - 1), (j as usize + 1).min(len - 1), part.min(256))
            }).collect()
        };
        let (xs, ys) = (axis(self.w, src.w), axis(self.h, src.h));
        let mix = |a: u32, b: u32, t: u32| if t == 0 || a == b { a } else { mul(a, 256 - t) + mul(b, t) };
        for (row, &(y0, y1, ty)) in self.px.chunks_exact_mut(self.w).zip(&ys) {
            let (r0, r1) = (&src.px[y0 * src.w..][..src.w], &src.px[y1 * src.w..][..src.w]);
            for (p, &(x0, x1, tx)) in row.iter_mut().zip(&xs) {
                *p = mix(mix(r0[x0], r0[x1], tx), if ty == 0 { 0 } else { mix(r1[x0], r1[x1], tx) }, ty);
            }
        }
    }

    /// Масштабирование с усреднением, в прямоугольник (x, y, w, h).
    pub fn image(&mut self, src: &Canvas, x: f32, y: f32, w: f32, h: f32) {
        let (kx, ky) = (src.w as f32 / w, src.h as f32 / h);
        self.paint(x, y, w, h, |px, py| sample(src, (px - x) * kx, (py - y) * ky, kx.max(1.0), ky.max(1.0)));
    }
}

/// Среднее по окошку ww x wh вокруг точки, 4x4 билинейных отсчёта.
fn sample(s: &Canvas, x: f32, y: f32, ww: f32, wh: f32) -> u32 {
    let mut acc = [0.0f32; 4];
    for k in 0..16 {
        let sx = x + ((k % 4) as f32 - 1.5) / 4.0 * ww - 0.5;
        let sy = y + ((k / 4) as f32 - 1.5) / 4.0 * wh - 0.5;
        let (fx, fy) = (sx - sx.floor(), sy - sy.floor());
        for (dx, dy, m) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
            let (ix, iy) = (sx.floor() as i32 + dx, sy.floor() as i32 + dy);
            if ix < 0 || iy < 0 || ix as usize >= s.w || iy as usize >= s.h { continue; }
            let c = s.px[iy as usize * s.w + ix as usize];
            for (i, a) in acc.iter_mut().enumerate() { *a += (c >> (i * 8) & 0xFF) as f32 * m; }
        }
    }
    (0..4).fold(0, |r, i| r | ((acc[i] / 16.0 + 0.5) as u32).min(255) << (i * 8))
}

// ---------------------------------------------------------------- шрифт

pub struct Type(fontdue::Font);

impl Type {
    pub fn new() -> Self {
        let bytes: &[u8] = include_bytes!("../assets/board.ttf");
        Type(fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).expect("встроенный шрифт"))
    }
    pub fn width(&self, s: &str, size: f32, gap: f32) -> f32 {
        s.chars().map(|c| self.0.metrics(c, size).advance_width + gap).sum::<f32>() - gap
    }
    /// x - левый край, cy - середина прописных букв.
    pub fn draw(&self, dst: &mut Canvas, s: &str, x: f32, cy: f32, size: f32, gap: f32, color: u32) {
        let (mut x, base) = (x, (cy + size * 0.35).round());
        for ch in s.chars() {
            let (m, cov) = self.0.rasterize(ch, size);
            let (gx, gy) = ((x + m.xmin as f32).round() as i32, base as i32 - m.ymin - m.height as i32);
            for (i, &c) in cov.iter().enumerate() {
                let (px, py) = (gx + (i % m.width) as i32, gy + (i / m.width) as i32);
                if c > 0 && px >= 0 && py >= 0 && (px as usize) < dst.w && (py as usize) < dst.h {
                    over(&mut dst.px[py as usize * dst.w + px as usize], premul(color, c as f32 / 255.0));
                }
            }
            x += m.advance_width + gap;
        }
    }
}
