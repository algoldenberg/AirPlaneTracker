//! Стиль «пиксель-ретро»: рисуем на крошечном холсте 186 точек шириной и увеличиваем без сглаживания.

use crate::canvas::*;
use crate::core::{Card, Top, Zone};
use crate::view::{Input, MARGIN, W};

/// Сторона одного «пикселя» в точках экрана.
const P: f32 = 2.0;
const LW: i32 = (W / P) as i32;
const TOP: i32 = 62;
const ROW: i32 = 11;
const LINK: i32 = TOP + 5 + ROW * 8 + 3;
const FULL: i32 = LINK + 17 + 7;

const BG: u32 = 0xFF14122B;
const BG2: u32 = 0xFF191736;
const FRAME: u32 = 0xFFF5C518;
const FRAME_D: u32 = 0xFFA8620F;
const INK: u32 = 0xFFFFF4DC;
const CYAN: u32 = 0xFF4FC3F7;
const PINK: u32 = 0xFFFF5D8F;
const GREEN: u32 = 0xFF6BE585;
const DIM: u32 = 0xFF3A3668;

/// 5x7, столбцами, младший бит сверху.
const FONT: &[(char, [u8; 5])] = &[
    ('0', [0x3E, 0x51, 0x49, 0x45, 0x3E]), ('1', [0x00, 0x42, 0x7F, 0x40, 0x00]), ('2', [0x72, 0x49, 0x49, 0x49, 0x46]),
    ('3', [0x21, 0x41, 0x49, 0x4D, 0x33]), ('4', [0x18, 0x14, 0x12, 0x7F, 0x10]), ('5', [0x27, 0x45, 0x45, 0x45, 0x39]),
    ('6', [0x3C, 0x4A, 0x49, 0x49, 0x31]), ('7', [0x41, 0x21, 0x11, 0x09, 0x07]), ('8', [0x36, 0x49, 0x49, 0x49, 0x36]),
    ('9', [0x46, 0x49, 0x49, 0x29, 0x1E]),
    ('A', [0x7C, 0x12, 0x11, 0x12, 0x7C]), ('B', [0x7F, 0x49, 0x49, 0x49, 0x36]), ('C', [0x3E, 0x41, 0x41, 0x41, 0x22]),
    ('D', [0x7F, 0x41, 0x41, 0x41, 0x3E]), ('E', [0x7F, 0x49, 0x49, 0x49, 0x41]), ('F', [0x7F, 0x09, 0x09, 0x09, 0x01]),
    ('G', [0x3E, 0x41, 0x41, 0x51, 0x73]), ('H', [0x7F, 0x08, 0x08, 0x08, 0x7F]), ('I', [0x00, 0x41, 0x7F, 0x41, 0x00]),
    ('J', [0x20, 0x40, 0x41, 0x3F, 0x01]), ('K', [0x7F, 0x08, 0x14, 0x22, 0x41]), ('L', [0x7F, 0x40, 0x40, 0x40, 0x40]),
    ('M', [0x7F, 0x02, 0x1C, 0x02, 0x7F]), ('N', [0x7F, 0x04, 0x08, 0x10, 0x7F]), ('O', [0x3E, 0x41, 0x41, 0x41, 0x3E]),
    ('P', [0x7F, 0x09, 0x09, 0x09, 0x06]), ('Q', [0x3E, 0x41, 0x51, 0x21, 0x5E]), ('R', [0x7F, 0x09, 0x19, 0x29, 0x46]),
    ('S', [0x26, 0x49, 0x49, 0x49, 0x32]), ('T', [0x01, 0x01, 0x7F, 0x01, 0x01]), ('U', [0x3F, 0x40, 0x40, 0x40, 0x3F]),
    ('V', [0x1F, 0x20, 0x40, 0x20, 0x1F]), ('W', [0x3F, 0x40, 0x38, 0x40, 0x3F]), ('X', [0x63, 0x14, 0x08, 0x14, 0x63]),
    ('Y', [0x03, 0x04, 0x78, 0x04, 0x03]), ('Z', [0x61, 0x59, 0x49, 0x4D, 0x43]),
    (' ', [0; 5]), ('-', [0x08; 5]), ('.', [0x00, 0x60, 0x60, 0x00, 0x00]), (':', [0x00, 0x36, 0x36, 0x00, 0x00]),
    ('/', [0x20, 0x10, 0x08, 0x04, 0x02]), ('?', [0x02, 0x01, 0x59, 0x09, 0x06]),
];

#[cfg(test)]
pub fn has(c: char) -> bool { FONT.iter().any(|f| f.0 == c) }

/// Самолётик, летит вправо.
const SPRITE: [&str; 11] = [
    "....##.......",
    ".....##......",
    "#....###.....",
    "##....###....",
    "############.",
    "#############",
    "############.",
    "##....###....",
    "#....###.....",
    ".....##......",
    "....##.......",
];

const TYPE_MS: u64 = 38;
const FLY_MS: u64 = 700;

pub struct Pixel { low: Canvas, wide: Canvas }

impl Pixel {
    pub fn new() -> Self { Pixel { low: Canvas::default(), wide: Canvas::default() } }

    pub fn moving(&self, now: u64, shown_at: u64, opened_at: u64, card: &Card) -> bool {
        // На ожидании крутится радар - но только пока табло на экране
        matches!(card, Card::Words(..)) || now < shown_at + 1_300 || now < opened_at + 1_500
    }

    /// Высота табло при доле раскрытия open.
    pub fn height(open: f32) -> f32 { steps(open) as f32 * P }

    pub fn zone(x: f32, y: f32) -> Zone {
        if !(0.0..W).contains(&x) || y < 0.0 { Zone::Nothing }
        else if y < TOP as f32 * P { Zone::Board }
        else if y >= LINK as f32 * P - 4.0 { Zone::Link }
        else { Zone::Nothing }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for j in y.max(0)..(y + h).min(self.low.h as i32) {
            for i in x.max(0)..(x + w).min(self.low.w as i32) { self.low.px[j as usize * self.low.w + i as usize] = c; }
        }
    }

    fn text(&mut self, s: &str, x: i32, y: i32, z: i32, c: u32) {
        for (n, ch) in s.chars().enumerate() {
            let g = FONT.iter().find(|f| f.0 == ch).map_or([0x7F, 0x41, 0x41, 0x41, 0x7F], |f| f.1);
            for (i, col) in g.iter().enumerate() {
                for j in 0..7 {
                    if col >> j & 1 == 1 { self.rect(x + (n as i32 * 6 + i as i32) * z, y + j * z, z, z, c); }
                }
            }
        }
    }

    /// Печатается слева направо, последние символы ещё мельтешат.
    fn typed(&mut self, s: &str, x: i32, y: i32, z: i32, c: u32, t: i64) {
        if t < 0 { return; }
        let n = t as u64 / TYPE_MS;
        for (i, ch) in s.chars().enumerate() {
            let i = i as u64;
            if ch == ' ' || i > n { continue; }
            let (ch, c) = if i + 3 > n { (FONT[hash((i * 13 + t as u64 / 45) as u32) as usize % 36].0, DIM) } else { (ch, c) };
            self.text(ch.encode_utf8(&mut [0; 4]), x + i as i32 * 6 * z, y, z, c);
        }
    }

    fn sprite(&mut self, x: i32, y: i32, c: u32) {
        for (j, row) in SPRITE.iter().enumerate() {
            for (i, b) in row.bytes().enumerate() {
                if b == b'#' { self.rect(x + i as i32, y + j as i32, 1, 1, c); }
            }
        }
    }

    pub fn draw(&mut self, out: &mut Canvas, i: &Input) {
        let rows = i.card.rows();
        let opened = (i.open > 0.0 || i.expanded) && !rows.is_empty();
        // Раскрывается ступеньками, как в старых играх
        let h = if opened { steps(i.open) } else { TOP };
        self.low.reset(LW as usize, h as usize);

        // Рамка со срезанными уголками
        self.rect(2, 0, LW - 4, h, FRAME_D);
        self.rect(0, 2, LW, h - 4, FRAME_D);
        self.rect(1, 1, LW - 2, h - 2, FRAME_D);
        self.rect(2, 0, LW - 4, h - 1, FRAME);
        self.rect(1, 1, LW - 2, h - 3, FRAME);
        self.rect(0, 2, LW, h - 5, FRAME);
        self.rect(3, 2, LW - 6, h - 5, BG);
        self.rect(2, 3, LW - 4, h - 7, BG);
        for y in (4..h - 4).step_by(2) { self.rect(2, y, LW - 4, 1, BG2); }

        let t = i.now as i64 - i.shown_at as i64 - 150;
        self.tile(i);
        match i.card.top() {
            Top::Words(a, b) => {
                self.typed(a, 62, 11, 2, INK, t);
                self.typed(b, 62, 34, if b.len() > 10 { 1 } else { 2 }, FRAME, t - 200);
            }
            Top::Flight { callsign, kind, from, to } => {
                self.typed(&callsign, 62, 11, 2, FRAME, t);
                if callsign.chars().count() < 8 {
                    let x = LW - 7 - kind.chars().count() as i32 * 6 + 1;
                    self.typed(&kind, x, 18, 1, CYAN, t - 250);
                }
                self.typed(&from, 62, 36, 2, INK, t - 100);
                self.typed(&to, LW - 7 - 34, 36, 2, INK, t - 500);
                // Самолётик пролетает по пунктиру от одного города к другому
                let (x0, x1) = (102, LW - 7 - 34 - 6);
                let p = (t as f32 / FLY_MS as f32).clamp(0.0, 1.0);
                let x = x0 - 4 + ((x1 - x0 - 10) as f32 * ease(p)) as i32;
                if t > 0 {
                    for d in (x0..x1).step_by(4) { self.rect(d, 42, 2, 1, if d < x { FRAME } else { DIM }); }
                    self.rect(x - 1, 41, 15, 3, BG);
                    self.sprite(x, 37, INK);
                }
            }
        }

        if opened {
            let t = i.now as i64 - i.opened_at as i64;
            for d in (8..LW - 8).step_by(4) { self.rect(d, TOP - 1, 2, 1, DIM); }
            for (r, (label, value)) in rows.iter().enumerate() {
                let y = TOP + 6 + r as i32 * ROW;
                if y + 8 > h - 4 { break; }
                let t = t - 120 - r as i64 * 60;
                self.typed(label, 8, y, 1, CYAN, t);
                self.typed(value, 64, y, 1, if r == 0 { FRAME } else { INK }, t - 60);
            }
            if h >= LINK + 17 + 4 {
                self.rect(8, LINK, LW - 16, 17, FRAME_D);
                self.rect(8, LINK, LW - 16, 15, FRAME);
                self.text("OPEN ON FLIGHTRADAR24", (LW - 125) / 2, LINK + 4, 1, BG);
            }
        }

        if i.hover {
            if !rows.is_empty() {
                let (x, y) = (LW / 2, TOP - 6);
                for d in 0..3 {
                    let w = if i.expanded { d } else { 2 - d };
                    self.rect(x - w, y + d, w * 2 + 1, 1, PINK);
                }
            }
            if let Some(on) = i.sound {
                let x = LW - 20;
                self.rect(x, 0, 10, 9, if on { GREEN } else { DIM });
                let ink = if on { BG } else { INK };
                self.rect(x + 1, 3, 2, 3, ink);
                self.rect(x + 3, 2, 1, 5, ink);
                self.rect(x + 4, 1, 1, 7, ink);
                if on {
                    self.rect(x + 6, 3, 1, 3, ink);
                    self.rect(x + 8, 2, 1, 5, ink);
                } else {
                    for d in 0..3 { self.rect(x + 6 + d, 3 + d, 1, 1, ink); self.rect(x + 8 - d, 3 + d, 1, 1, ink); }
                }
            }
            self.rect(LW - 9, 0, 9, 9, PINK);
            for d in 0..5 {
                self.rect(LW - 7 + d, 2 + d, 1, 1, INK);
                self.rect(LW - 3 - d, 2 + d, 1, 1, INK);
            }
        }

        // Поля и жёсткая тень, потом увеличение: точки остаются квадратными и одинаковыми при любом масштабе
        let full = if opened { FULL } else { TOP };
        const M: i32 = (MARGIN / P) as i32;
        self.wide.reset((LW + M * 2) as usize, (full + M * 2) as usize);
        for (d, shadow) in [(M + 2, true), (M, false)] {
            for y in 0..self.low.h {
                for x in 0..self.low.w {
                    let c = self.low.px[y * self.low.w + x];
                    if c != 0 { self.wide.px[(y + d as usize) * self.wide.w + x + d as usize] = if shadow { 0x6600_0000 } else { c }; }
                }
            }
        }
        out.reset(((W + MARGIN * 2.0) * i.scale).ceil() as usize, ((full as f32 * P + MARGIN * 2.0) * i.scale).ceil() as usize);
        out.enlarge(&self.wide, P * i.scale);
    }

    fn tile(&mut self, i: &Input) {
        const S: i32 = 48;
        let (x, y) = (7, 7);
        if let Some(l) = i.logo {
            self.rect(x, y, S, S, INK);
            // Логотип в 22 крупных пикселя, цвета огрублены
            const N: usize = 22;
            let mut s = Canvas::new(N, N);
            let f = (N as f32 / l.w as f32).min(N as f32 / l.h as f32);
            let (w, h) = (l.w as f32 * f, l.h as f32 * f);
            s.image(l, (N as f32 - w) / 2.0, (N as f32 - h) / 2.0, w, h);
            for (n, &c) in s.px.iter().enumerate() {
                let a = c >> 24;
                if a < 110 { continue; }
                let q = |sh: u32| ((((c >> sh & 0xFF) * 255 / a).min(255) + 25) / 51 * 51).min(255) << sh;
                self.rect(x + 2 + (n % N) as i32 * 2, y + 2 + (n / N) as i32 * 2, 2, 2, 0xFF00_0000 | q(16) | q(8) | q(0));
            }
        } else if matches!(i.card, Card::Words(..)) {
            // Радар
            self.rect(x, y, S, S, 0xFF0A2A1C);
            let a0 = i.now as f32 / 2_400.0 * std::f32::consts::TAU;
            for j in 0..S / 2 {
                for n in 0..S / 2 {
                    let (dx, dy) = (n as f32 - 11.5, j as f32 - 11.5);
                    let r = dx.hypot(dy);
                    if r > 11.3 { continue; }
                    let lag = (a0 - dy.atan2(dx)).rem_euclid(std::f32::consts::TAU);
                    let blip = (n == 16 && j == 7 || n == 6 && j == 14) && lag < 2.5;
                    let c = if blip { INK } else if lag < 0.16 { GREEN } else if lag < 0.6 { 0xFF2F8F55 } else if lag < 1.2 { 0xFF1B5A38 }
                        else if r > 10.4 || (r - 5.5).abs() < 0.5 { 0xFF1F6B42 } else { continue };
                    self.rect(x + n * 2, y + j * 2, 2, 2, c);
                }
            }
        } else {
            self.rect(x, y, S, S, 0xFF2A2660);
            for (j, row) in SPRITE.iter().enumerate() {
                for (n, b) in row.bytes().enumerate() {
                    if b == b'#' { self.rect(x + 4 + n as i32 * 3, y + 8 + j as i32 * 3, 3, 3, INK); }
                }
            }
        }
        for (cx, cy) in [(x, y), (x + S - 1, y), (x, y + S - 1), (x + S - 1, y + S - 1)] { self.rect(cx, cy, 1, 1, BG); }
    }
}

fn steps(open: f32) -> i32 {
    if open >= 1.0 { FULL } else { (TOP + ((FULL - TOP) as f32 * open / 6.0).round() as i32 * 6).min(FULL) }
}

fn ease(p: f32) -> f32 { 1.0 - (1.0 - p) * (1.0 - p) }
