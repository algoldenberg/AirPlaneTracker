//! Стиль «перекидное табло»: металлическая рамка, ячейки с буквами, которые перелистываются до нужной.

use crate::canvas::*;
use crate::core::Top;
use crate::sound::Tick;
use crate::view::{Input, MARGIN, W};
use std::collections::HashMap;

const TOP: f32 = 130.0;
const GAP: f32 = 4.0;
const ROW: f32 = 23.0;
const ROWS: usize = 8;
const COLS: usize = 18;
const DETAIL: f32 = 12.0 + ROW * ROWS as f32 + 8.0 + 30.0 + 12.0;
const LINK: f32 = TOP + GAP + 12.0 + ROW * ROWS as f32 + 8.0;
const FLIP_MS: u64 = 62;

const CREAM: u32 = 0xFFF7EEDF;
const NAVY: u32 = 0xFF0B1240;
const DARK: u32 = 0xFF0C0C0C;
const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const ARROW: &str = ">";

const PLANE: &[(f32, f32)] = &[
    (0.0, -12.0), (1.6, -9.5), (1.6, -3.5), (11.5, 3.0), (11.5, 5.4), (1.6, 2.3), (1.6, 7.8), (4.6, 10.2), (4.6, 12.0), (0.0, 10.7),
    (-4.6, 12.0), (-4.6, 10.2), (-1.6, 7.8), (-1.6, 2.3), (-11.5, 5.4), (-11.5, 3.0), (-1.6, -3.5), (-1.6, -9.5),
];

/// Самолётик, летящий вправо вверх.
pub fn plane(x: f32, y: f32, k: f32) -> Vec<(f32, f32)> {
    let (s, c) = 45f32.to_radians().sin_cos();
    PLANE.iter().map(|(a, b)| (x + (a * c - b * s) * k, y + (a * s + b * c) * k)).collect()
}

struct Cell { x: f32, y: f32, w: f32, h: f32, size: f32, from: String, to: String, at: u64, flips: u64 }

impl Cell {
    fn done(&self, now: u64) -> bool { now >= self.at + self.flips * FLIP_MS }
    /// Что написано на n-й карточке стопки.
    fn face(&self, n: u64, seed: u32) -> String {
        if n == 0 { return self.from.clone(); }
        if n >= self.flips { return self.to.clone(); }
        if self.to.len() > 1 || self.to == ARROW { return String::new(); }
        (LETTERS[hash(seed * 97 + n as u32) as usize % LETTERS.len()] as char).to_string()
    }
}

pub struct Flap {
    font: Type,
    scale: f32,
    /// Готовые картинки ячеек: надпись, ширина, высота.
    faces: HashMap<(String, i32, i32), Canvas>,
    top: Canvas,
    detail: Canvas,
    labels: Vec<&'static str>,
    tmp: Canvas,
    head: Vec<Cell>,
    rows: Vec<Cell>,
    shown_at: u64,
    opened_at: u64,
    /// Щелчки, которые ещё не озвучены.
    pub ticks: Vec<Tick>,
}

/// Новая раскладка ячеек: где надпись сменилась, ячейка перелистнётся.
fn merge(old: &mut Vec<Cell>, new: Vec<Cell>, restart: bool, now: u64, ticks: &mut Vec<Tick>) {
    let same = old.len() == new.len() && old.iter().zip(&new).all(|(a, b)| a.x == b.x && a.w == b.w);
    let prev = std::mem::take(old);
    *old = new;
    let fresh = restart || !same;
    for (i, c) in old.iter_mut().enumerate() {
        if let (false, Some(p)) = (fresh, prev.get(i)) {
            if c.to == p.to {
                (c.from, c.at, c.flips) = (p.from.clone(), p.at, p.flips);
                continue;
            }
            (c.from, c.at, c.flips) = (p.to.clone(), now, 3);
        }
        // Пустые мелкие ячейки молчат; прореживает густой треск уже сам звук
        let big = c.h > 30.0;
        if !big && c.to.is_empty() { continue; }
        ticks.extend((1..=c.flips).map(|n| Tick { at: c.at + n * FLIP_MS, weight: if big { 1.0 } else { 0.0 } }));
    }
}

impl Flap {
    pub fn new() -> Self {
        Flap {
            font: Type::new(), scale: 0.0, faces: HashMap::new(), top: Canvas::default(), detail: Canvas::default(), labels: vec![],
            tmp: Canvas::default(), head: vec![], rows: vec![], shown_at: u64::MAX, opened_at: u64::MAX, ticks: vec![],
        }
    }

    pub fn moving(&self, now: u64) -> bool {
        self.head.iter().chain(&self.rows).any(|c| !c.done(now))
    }

    /// Высота табло при доле раскрытия open.
    pub fn height(open: f32) -> f32 { if open > 0.0 { TOP + GAP + DETAIL * open } else { TOP } }

    pub fn zone(x: f32, y: f32) -> crate::core::Zone {
        use crate::core::Zone::*;
        if !(0.0..W).contains(&x) || y < 0.0 { Nothing } else if y < TOP { Board } else if y >= LINK - 4.0 { Link } else { Nothing }
    }

    fn layout_head(top: &Top, start: u64) -> Vec<Cell> {
        let (x0, x1) = (108.0, W - 11.0);
        let mut v: Vec<Cell> = vec![];
        let row = |v: &mut Vec<Cell>, s: &str, x: f32, width: f32, n: usize, y: f32| {
            let w = (width + 3.0) / n as f32;
            for i in 0..n {
                let to = s.chars().nth(i).filter(|c| *c != ' ').map(String::from).unwrap_or_default();
                let order = v.len() as u64;
                v.push(Cell {
                    x: x + i as f32 * w, y, w: w - 3.0, h: 50.0, size: (w * 1.55).min(48.0), from: String::new(), to,
                    at: start + order % 7 * 35, flips: 4 + order % 7,
                });
            }
        };
        match top {
            Top::Words(a, b) => {
                let n = a.len().max(b.len()).max(10);
                row(&mut v, a, x0, x1 - x0, n, 11.0);
                row(&mut v, b, x0, x1 - x0, n, 69.0);
            }
            Top::Flight { callsign, kind, from, to } => {
                let n = callsign.chars().count().max(6);
                row(&mut v, callsign, x0, x1 - x0 - 65.0, n, 11.0);
                let one = |x, w, s: &str, y, size, at| Cell { x, y, w, h: 50.0, size, from: String::new(), to: s.into(), at: start + at, flips: 3 };
                v.push(one(x1 - 62.0, 62.0, kind, 11.0, 25.0, 300));
                row(&mut v, from, x0, 99.0, 3, 69.0);
                v.push(one(x0 + 102.0, 49.0, ARROW, 69.0, 0.0, 250));
                row(&mut v, to, x1 - 99.0, 99.0, 3, 69.0);
            }
        }
        v
    }

    fn layout_rows(rows: &[(&'static str, String)], start: u64) -> Vec<Cell> {
        let (x0, w) = (90.0, (W - 12.0 - 90.0 + 1.5) / COLS as f32);
        let mut v = vec![];
        for (r, (_, s)) in rows.iter().enumerate() {
            for i in 0..COLS {
                let to = s.chars().nth(i).filter(|c| *c != ' ').map(String::from).unwrap_or_default();
                let flips = if to.is_empty() { 1 } else { 3 + (hash((r * 31 + i) as u32) % 3) as u64 };
                v.push(Cell {
                    x: x0 + i as f32 * w, y: 12.0 + r as f32 * ROW, w: w - 1.5, h: ROW - 3.0, size: 17.5, from: String::new(), to,
                    at: start + 90 + r as u64 * 45 + i as u64 * 14, flips,
                });
            }
        }
        v
    }

    pub fn draw(&mut self, out: &mut Canvas, i: &Input) {
        let k = i.scale;
        if self.scale != k {
            self.scale = k;
            self.faces.clear();
            self.top = panel(TOP, k);
            self.detail = Canvas::default();
        }
        let restart = self.shown_at != i.shown_at;
        self.shown_at = i.shown_at;
        merge(&mut self.head, Self::layout_head(&i.card.top(), i.shown_at + 120), restart, i.now, &mut self.ticks);

        let opened = i.open > 0.0 || i.expanded;
        let rows = i.card.rows();
        if opened && !rows.is_empty() {
            let restart = self.opened_at != i.opened_at && i.expanded;
            if restart { self.opened_at = i.opened_at; }
            merge(&mut self.rows, Self::layout_rows(&rows, i.opened_at), restart, i.now, &mut self.ticks);
        } else {
            self.rows.clear();
            self.detail = Canvas::default();
            self.tmp = Canvas::default();
        }

        let full = if opened { TOP + GAP + DETAIL } else { TOP };
        out.reset(((W + MARGIN * 2.0) * k).ceil() as usize, ((full + MARGIN * 2.0) * k).ceil() as usize);
        let m = (MARGIN * k).round() as i32;

        // Нижняя панель откидывается вниз на петлях
        if opened && !self.rows.is_empty() {
            let labels: Vec<_> = rows.iter().map(|r| r.0).collect();
            if self.detail.w == 0 || self.labels != labels {
                self.labels = labels;
                self.detail = self.detail_panel(&rows, k);
            }
            let mut tmp = std::mem::take(&mut self.tmp);
            tmp.clone_from(&self.detail);
            let pad = MARGIN * k;
            let rows = std::mem::take(&mut self.rows);
            for (n, c) in rows.iter().enumerate() { self.cell(&mut tmp, c, n as u32, i.now, pad, 0.6); }
            self.rows = rows;
            let y = m + ((TOP + GAP) * k).round() as i32;
            let (from, to) = (m as usize, tmp.h);
            out.blit_rows(&tmp, 0, y, from, to, (to - from) as f32 * i.open, 0.45 + 0.55 * i.open);
            self.tmp = tmp;
            for x in [70.0, W - 70.0 - 22.0] {
                out.round((MARGIN + x) * k, (MARGIN + TOP - 5.0) * k, 22.0 * k, (GAP + 10.0) * k, 2.5 * k, DARK);
                out.round((MARGIN + x + 1.0) * k, (MARGIN + TOP - 4.0) * k, 20.0 * k, (GAP + 8.0) * k, 2.0 * k, 0xFF3B3B3B);
                out.round((MARGIN + x + 1.0) * k, (MARGIN + TOP + GAP / 2.0 - 0.5) * k, 20.0 * k, k, 0.0, DARK);
            }
        }

        out.blit(&self.top, 0, 0);
        self.tile(out, i, k);
        let head = std::mem::take(&mut self.head);
        for (n, c) in head.iter().enumerate() { self.cell(out, c, n as u32 + 500, i.now, MARGIN * k, 1.0); }
        self.head = head;

        if i.hover {
            let p = |v: f32| (MARGIN + v) * k;
            if !i.card.rows().is_empty() {
                let (x, y, d) = (W / 2.0, TOP - 5.3, if i.expanded { -1.8 } else { 1.8 });
                out.line(p(x - 5.0), p(y - d), p(x), p(y + d), 1.6 * k, CREAM);
                out.line(p(x), p(y + d), p(x + 5.0), p(y - d), 1.6 * k, CREAM);
            }
            out.round(p(W - 15.0), p(-3.0), 18.0 * k, 18.0 * k, 9.0 * k, DARK);
            out.round(p(W - 14.0), p(-2.0), 16.0 * k, 16.0 * k, 8.0 * k, 0xFF444444);
            if let Some(on) = i.sound {
                out.round(p(W - 37.0), p(-3.0), 18.0 * k, 18.0 * k, 9.0 * k, DARK);
                out.round(p(W - 36.0), p(-2.0), 16.0 * k, 16.0 * k, 8.0 * k, 0xFF444444);
                let (x, y) = (W - 28.0, 6.0);
                let horn = [(-5.0, -1.6), (-3.0, -1.6), (0.0, -4.2), (0.0, 4.2), (-3.0, 1.6), (-5.0, 1.6)];
                out.poly(&horn.map(|(a, b)| (p(x + a), p(y + b))), CREAM);
                if on {
                    for (d, h) in [(2.2, 1.6), (4.4, 3.0)] {
                        out.line(p(x + d - 0.6), p(y - h), p(x + d), p(y), 1.1 * k, CREAM);
                        out.line(p(x + d), p(y), p(x + d - 0.6), p(y + h), 1.1 * k, CREAM);
                    }
                } else {
                    out.line(p(x + 2.0), p(y - 1.8), p(x + 5.2), p(y + 1.8), 1.2 * k, CREAM);
                    out.line(p(x + 2.0), p(y + 1.8), p(x + 5.2), p(y - 1.8), 1.2 * k, CREAM);
                }
            }
            let (x, y) = (W - 6.0, 6.0);
            out.line(p(x - 3.0), p(y - 3.0), p(x + 3.0), p(y + 3.0), 1.5 * k, CREAM);
            out.line(p(x - 3.0), p(y + 3.0), p(x + 3.0), p(y - 3.0), 1.5 * k, CREAM);
        }
    }

    /// Плашка авиакомпании слева.
    fn tile(&mut self, out: &mut Canvas, i: &Input, k: f32) {
        let (x, y, w, h) = ((MARGIN + 11.0) * k, (MARGIN + 11.0) * k, 90.0 * k, 108.0 * k);
        let bg = if i.logo.is_some() { 0xFFF3ECDF } else { NAVY };
        out.round_with(x, y, w, h, 3.0 * k, |px, py| grain(bg, px, py, 0.05));
        if let Some(l) = i.logo {
            let f = (74.0 * k / l.w as f32).min(74.0 * k / l.h as f32);
            let (lw, lh) = (l.w as f32 * f, l.h as f32 * f);
            out.image(l, x + (w - lw) / 2.0, y + (h - lh) / 2.0, lw, lh);
        } else {
            let pts = plane(x + w / 2.0, y + h / 2.0, 2.5 * k);
            out.poly(&pts, CREAM);
        }
    }

    fn detail_panel(&self, rows: &[(&'static str, String)], k: f32) -> Canvas {
        let mut c = panel(DETAIL, k);
        let p = |v: f32| (MARGIN + v) * k;
        for (r, (label, _)) in rows.iter().enumerate() {
            self.font.draw(&mut c, label, p(14.0), p(12.0 + r as f32 * ROW + (ROW - 3.0) / 2.0), 12.5 * k, 0.8 * k, 0xFFB9B2A4);
        }
        let y = LINK - TOP - GAP;
        c.round(p(12.0), p(y), (W - 24.0) * k, 30.0 * k, 3.0 * k, DARK);
        c.round_with(p(13.0), p(y + 1.0), (W - 26.0) * k, 28.0 * k, 2.5 * k, |x, y| grain(CREAM, x, y, 0.05));
        let (s, size, gap) = ("OPEN ON FLIGHTRADAR24", 15.0 * k, 1.0 * k);
        self.font.draw(&mut c, s, p(W / 2.0) - self.font.width(s, size, gap) / 2.0, p(y + 15.0), size, gap, 0xFF1A1A1A);
        c
    }

    fn face(&mut self, s: &str, c: &Cell) -> &Canvas {
        let k = self.scale;
        let (w, h) = ((c.w * k).round() as i32, (c.h * k).round() as i32);
        let font = &self.font;
        self.faces.entry((s.to_string(), w, h)).or_insert_with(|| {
            let mut t = Canvas::new(w as usize, h as usize);
            let (fw, fh) = (w as f32, h as f32);
            let r = (c.h * 0.07).max(1.2) * k;
            t.round(0.0, 0.0, fw, fh, r, 0xFF3A3A39);
            t.round_with(0.0, 0.8 * k, fw, fh - 0.8 * k, r, |x, y| {
                // Верхняя половинка чуть темнее к сгибу, нижняя - светлее
                let half = (y / fh * 2.0).fract();
                grain(shade(0xFF2A2A29, 1.0 - 0.22 * half), x, y, 0.10)
            });
            if s == ARROW {
                let (cx, cy, l) = (fw / 2.0, fh / 2.0, 15.0 * k);
                t.line(cx - l, cy, cx + l, cy, 3.2 * k, CREAM);
                t.line(cx + l - 9.0 * k, cy - 9.0 * k, cx + l, cy, 3.2 * k, CREAM);
                t.line(cx + l - 9.0 * k, cy + 9.0 * k, cx + l, cy, 3.2 * k, CREAM);
            } else if !s.is_empty() {
                let size = c.size * k;
                let (width, room) = (font.width(s, size, 0.0), fw - 2.6 * k);
                if width <= room {
                    font.draw(&mut t, s, (fw - width) / 2.0, fh / 2.0, size, 0.0, CREAM);
                } else {
                    // Широкие W и M сужаем, а не уменьшаем: строка остаётся одной высоты
                    let mut g = Canvas::new(width.ceil() as usize, h as usize);
                    font.draw(&mut g, s, 0.0, fh / 2.0, size, 0.0, CREAM);
                    t.image(&g, (fw - room) / 2.0, 0.0, room, fh);
                }
            }
            t
        })
    }

    fn cell(&mut self, out: &mut Canvas, c: &Cell, seed: u32, now: u64, pad: f32, lug: f32) {
        let k = self.scale;
        let (x, y) = ((pad + c.x * k).round() as i32, (pad + c.y * k).round() as i32);
        let t = now.saturating_sub(c.at);
        let n = (t / FLIP_MS).min(c.flips);
        let f = (t % FLIP_MS) as f32 / FLIP_MS as f32;
        let cur = c.face(n, seed);
        let a = self.face(&cur, c);
        let (h, mid) = (a.h, a.h / 2);
        if n >= c.flips || now < c.at {
            out.blit(a, x, y);
        } else {
            let next = c.face(n + 1, seed);
            out.blit_rows(a, x, y + mid as i32, mid, h, (h - mid) as f32, 1.0);
            if f < 0.5 {
                let s = (f * std::f32::consts::PI).cos() * mid as f32;
                out.blit_rows(self.face(&next, c), x, y, 0, mid, mid as f32, 0.6 + 0.4 * f * 2.0);
                out.blit_rows(self.face(&cur, c), x, y + mid as i32 - s.round() as i32, 0, mid, s, 1.0 - 0.5 * f);
            } else {
                let b = self.face(&next, c);
                out.blit_rows(b, x, y, 0, mid, mid as f32, 1.0);
                let s = -(f * std::f32::consts::PI).cos() * (h - mid) as f32;
                out.blit_rows(b, x, y + mid as i32, mid, h, s, 0.75 + 0.25 * f);
            }
        }
        // Сгиб и петли по бокам
        let (fx, fy, fw) = (x as f32, (y + mid as i32) as f32, (c.w * k).round());
        let lw = (1.2 * k * lug).max(1.0).round();
        out.round(fx, fy - (lw / 2.0).floor(), fw, lw, 0.0, if lug == 1.0 { 0xFF0A0A0A } else { 0x700A0A0A });
        if lug == 1.0 {
            for ex in [fx - 0.5 * k, fx + fw - 2.5 * k] {
                out.round(ex, fy - 5.0 * k, 3.0 * k, 10.0 * k, 1.2 * k, DARK);
                out.round(ex + 0.6 * k, fy - 4.0 * k, 1.5 * k, 8.0 * k, 0.7 * k, 0xFF5A5A58);
            }
        }
    }
}

fn grain(c: u32, x: f32, y: f32, amount: f32) -> u32 {
    let n = (hash(x as u32 * 7919 + y as u32 * 104_729) & 0xFF) as f32 / 255.0;
    shade(c, 1.0 - amount * n)
}

/// Рамка с тенью: отдельная картинка с полями MARGIN.
fn panel(h: f32, k: f32) -> Canvas {
    let mut c = Canvas::new(((W + MARGIN * 2.0) * k).ceil() as usize, ((h + MARGIN * 2.0) * k).ceil() as usize);
    let (m, w, h) = (MARGIN * k, W * k, h * k);
    c.paint(0.0, 0.0, w + 2.0 * m, h + 2.0 * m, |x, y| {
        let d = sd_round(x, y, m, m + 2.0 * k, w, h, 9.0 * k).max(0.0) / (9.0 * k);
        if d >= 1.0 { 0 } else { premul(0xFF00_0000, 0.42 * (1.0 - d) * (1.0 - d)) }
    });
    c.round(m, m, w, h, 9.0 * k, 0xFF070707);
    c.round_with(m + k, m + k, w - 2.0 * k, h - 2.0 * k, 8.0 * k, |x, y| {
        // Фаска: блик у верхнего и левого края, потёртости по кромке
        let edge = -sd_round(x, y, m + k, m + k, w - 2.0 * k, h - 2.0 * k, 8.0 * k) / k;
        let wear = hash((x / (3.0 * k)) as u32 * 31 + (y / (2.0 * k)) as u32 * 977) % 23 == 0;
        let base = if edge < 1.2 { if wear { 0xFF8A8A86 } else { 0xFF5C5C5A } } else if edge < 6.0 { 0xFF323231 } else { 0xFF232322 };
        grain(base, x, y, 0.22)
    });
    c.round(m + 8.0 * k, m + 8.0 * k, w - 16.0 * k, h - 16.0 * k, 4.0 * k, 0xFF090909);
    c
}
