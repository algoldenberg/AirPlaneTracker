//! Всё, что общего у окон на обеих системах: выезд из-за края, раскрытие, выбор стиля, клики.
//! Система даёт время, масштаб и мышь, а назад получает готовую картинку.

use crate::canvas::Canvas;
use crate::core::*;
use crate::{flap::Flap, logo, pixel::Pixel, sound};

pub const W: f32 = 372.0;
/// Прозрачные поля вокруг табло (под тень).
pub const MARGIN: f32 = 12.0;
const SLIDE_MS: u64 = 280;
const OPEN_MS: u64 = 360;
pub const FRAME_MS: u32 = 24;
pub const CORNER_MS: u32 = 200;
/// Размер чувствительного угла на macOS.
#[cfg_attr(windows, allow(dead_code))]
pub const CORNER: f64 = 14.0;
/// Размер уголка, за который тянут масштаб.
#[cfg_attr(not(windows), allow(dead_code))]
pub const GRIP: f32 = 15.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Theme { Flap, Pixel }

pub enum Style { Flap(Box<Flap>), Pixel(Box<Pixel>) }

/// Что стилю нужно знать для кадра.
pub struct Input<'a> {
    pub card: &'a Card,
    pub logo: Option<&'a Canvas>,
    pub hover: bool,
    pub expanded: bool,
    /// Кнопка звука: None - нет вовсе, иначе включён ли.
    pub sound: Option<bool>,
    /// Доля раскрытия 0..1, уже со сглаживанием.
    pub open: f32,
    pub now: u64,
    /// Когда показали карточку и когда начали раскрывать.
    pub shown_at: u64,
    pub opened_at: u64,
    pub scale: f32,
}

#[derive(Default, Clone, Copy)]
struct Tween { from: f32, to: f32, at: u64, ms: u64 }

impl Tween {
    fn get(&self, now: u64) -> f32 {
        let q = 1.0 - (now.saturating_sub(self.at) as f32 / self.ms.max(1) as f32).min(1.0);
        self.from + (self.to - self.from) * (1.0 - q * q * q)
    }
    fn go(&mut self, to: f32, now: u64, ms: u64) { *self = Tween { from: self.get(now), to, at: now, ms }; }
    fn done(&self, now: u64) -> bool { now >= self.at + self.ms }
}

pub enum Step {
    /// Картинка в `canvas`; `pos` - доля выдвинутости из-за левого края.
    Draw { pos: f32 },
    Hidden,
}

pub struct View {
    pub deck: Deck,
    pub theme: Theme,
    pub canvas: Canvas,
    /// Высота нарисованного табло без полей, в точках; при раскрытии растёт плавно.
    pub height: f32,
    /// Угол с ручкой размера: (вправо?, вниз?).
    pub grip: Option<(bool, bool)>,
    /// Громкость 0..1; None - звука на этой системе нет.
    pub volume: Option<f32>,
    /// Готовый звук, который пора проиграть.
    pub sound: Option<(Vec<i16>, u32)>,
    heard: (u64, u64),
    style: Option<Style>,
    /// Последняя показанная карточка: нужна, пока табло уезжает.
    last: Card,
    logo: Option<(String, Option<Canvas>)>,
    slide: Tween,
    open: Tween,
    shown_at: u64,
    opened_at: u64,
    dirty: bool,
}

impl View {
    pub fn new(theme: Theme) -> Self {
        View {
            deck: Deck::default(), theme, canvas: Canvas::default(), height: 0.0, grip: None, volume: None, sound: None, heard: (0, 0), style: None, last: WAITING, logo: None,
            slide: Tween::default(), open: Tween::default(), shown_at: 0, opened_at: 0, dirty: false,
        }
    }

    pub fn apply(&mut self, a: Act, now: u64) {
        match a {
            Act::None => return,
            Act::Show => {
                if self.slide.to == 0.0 { self.slide.go(1.0, now, SLIDE_MS); }
                self.shown_at = now;
            }
            Act::Hide => { self.slide.go(0.0, now, SLIDE_MS); }
            Act::Redraw => {}
        }
        if let Some(c) = &self.deck.card { self.last = c.clone(); }
        let want = if self.deck.expanded { 1.0 } else { 0.0 };
        if a != Act::Hide && self.open.to != want {
            self.open.go(want, now, OPEN_MS);
            self.opened_at = now;
        }
        self.dirty = true;
    }

    pub fn visible(&self) -> bool { self.slide.to > 0.0 }

    /// Нужны ли ещё кадры; если нет, систему можно не будить.
    pub fn animating(&self, now: u64) -> bool {
        self.dirty || self.style.is_some() && (!self.slide.done(now) || !self.open.done(now) || match &self.style {
            Some(Style::Flap(s)) => s.moving(now),
            Some(Style::Pixel(s)) => s.moving(now, self.shown_at, self.opened_at, &self.last),
            None => false,
        })
    }

    pub fn step(&mut self, now: u64, scale: f32) -> Step {
        let pos = self.slide.get(now);
        if self.slide.to == 0.0 && self.slide.done(now) {
            // Спрятались - отдаём всё, что нужно было только для картинки
            (self.style, self.logo, self.canvas) = (None, None, Canvas::default());
            (self.open, self.dirty) = (Tween::default(), false);
            return Step::Hidden;
        }
        // Уезжая, картинка не меняется: рисовать заново незачем
        if self.slide.to == 0.0 && self.canvas.w > 0 { self.dirty = false; return Step::Draw { pos }; }
        let right = matches!((&self.style, self.theme), (Some(Style::Flap(_)), Theme::Flap) | (Some(Style::Pixel(_)), Theme::Pixel));
        if !right {
            self.style = Some(match self.theme {
                Theme::Flap => Style::Flap(Box::new(Flap::new())),
                Theme::Pixel => Style::Pixel(Box::new(Pixel::new())),
            });
        }
        let logo = self.logo.as_ref().filter(|l| Some(l.0.as_str()) == self.last.airline()).and_then(|l| l.1.as_ref());
        let i = Input {
            card: &self.last, logo, hover: self.deck.hover, expanded: self.deck.expanded, sound: self.volume.map(|v| v > 0.0), open: self.open.get(now), now,
            shown_at: self.shown_at, opened_at: self.opened_at, scale,
        };
        match self.style.as_mut().unwrap() {
            Style::Flap(s) => s.draw(&mut self.canvas, &i),
            Style::Pixel(s) => s.draw(&mut self.canvas, &i),
        }
        let open = if self.last.rows().is_empty() { 0.0 } else { self.open.get(now) };
        self.height = match self.theme { Theme::Flap => Flap::height(open), Theme::Pixel => Pixel::height(open) };
        self.listen(now);
        if let (true, Some(g)) = (self.deck.hover, self.grip) { self.draw_grip(g, scale); }
        self.dirty = false;
        Step::Draw { pos }
    }

    /// Какой звук соответствует тому, что сейчас началось на экране.
    fn listen(&mut self, now: u64) {
        let new = (self.shown_at != self.heard.0, self.opened_at != self.heard.1);
        self.heard = (self.shown_at, self.opened_at);
        let vol = self.volume.unwrap_or(0.0);
        let pcm = match self.style.as_mut() {
            Some(Style::Flap(s)) => {
                // Очередь щелчков забираем и без звука, чтобы не накопилась
                let mut t = std::mem::take(&mut s.ticks);
                if new.1 && !new.0 { t.push(sound::Tick { at: now + OPEN_MS * 2 / 3, weight: 3.0 }); }
                if t.is_empty() || vol == 0.0 { return; }
                for x in &mut t { x.at = x.at.saturating_sub(now); }
                self.sound = Some((sound::flaps(&t, vol), sound::FLAP_RATE));
                return;
            }
            Some(Style::Pixel(_)) if vol > 0.0 => match (new, &self.last) {
                ((true, _), Card::Flight { f, .. }) => sound::pixel_flight(f.callsign.len().max(4) + 6, vol),
                ((true, _), _) => sound::pixel_radar(vol),
                ((_, true), _) if self.deck.expanded => sound::pixel_open(vol),
                ((_, true), _) => sound::pixel_close(vol),
                _ => return,
            },
            _ => return,
        };
        self.sound = Some((pcm, sound::RATE));
    }

    /// Короткая проба: чтобы сразу услышать выбранную громкость.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn try_sound(&mut self) {
        let vol = self.volume.unwrap_or(0.0);
        self.dirty |= self.visible();
        if vol == 0.0 { return; }
        self.sound = Some(match self.theme {
            Theme::Flap => {
                let t: Vec<_> = (0..14).map(|i| sound::Tick { at: 20 + i * 47, weight: 1.0 }).collect();
                (sound::flaps(&t, vol), sound::FLAP_RATE)
            }
            Theme::Pixel => (sound::pixel_open(vol), sound::RATE),
        });
    }

    fn draw_grip(&mut self, (right, bottom): (bool, bool), k: f32) {
        let color = if self.theme == Theme::Flap { 0xFFF7EEDF } else { 0xFFFF5D8F };
        let (cx, cy) = (if right { W } else { 0.0 }, if bottom { self.height } else { 0.0 });
        let at = |dx: f32, dy: f32| ((MARGIN + if right { cx - dx } else { cx + dx }) * k, (MARGIN + if bottom { cy - dy } else { cy + dy }) * k);
        for d in [6.0, 10.0, 14.0] {
            let ((x1, y1), (x2, y2)) = (at(d, 3.0), at(3.0, d));
            self.canvas.line(x1, y1, x2, y2, 1.5 * k, color);
        }
    }

    /// Полная высота раскрытого табло без полей.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn full_height(&self) -> f32 {
        match self.theme { Theme::Flap => Flap::height(1.0), Theme::Pixel => Pixel::height(1.0) }
    }

    /// Мышь на ручке размера? Координаты картинки, в точках.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn on_grip(&self, x: f32, y: f32) -> bool {
        self.visible() && self.grip.is_some_and(|(r, b)| {
            let (dx, dy) = (x - MARGIN - if r { W } else { 0.0 }, y - MARGIN - if b { self.height } else { 0.0 });
            (if r { -dx } else { dx }) < GRIP && (if b { -dy } else { dy }) < GRIP && dx.abs() < GRIP && dy.abs() < GRIP
        })
    }

    /// Перерисовать (сменился масштаб или место).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn touch(&mut self) { self.dirty |= self.visible(); }

    /// Код авиакомпании, логотип которой пора загрузить; повторно не просит.
    pub fn wants_logo(&mut self) -> Option<String> {
        if !self.visible() { return None; }
        let code = self.last.airline()?.to_string();
        if self.logo.as_ref().is_some_and(|l| l.0 == code) { return None; }
        let hit = logo::cached(&code).and_then(|b| logo::decode(&b));
        let found = hit.is_some();
        self.logo = Some((code.clone(), hit));
        self.dirty = true;
        (!found).then_some(code)
    }

    pub fn set_logo(&mut self, code: &str, png: Option<Vec<u8>>) {
        let img = png.as_deref().and_then(logo::decode);
        if let (Some(b), Some(_)) = (&png, &img) { logo::save(code, b); }
        if let Some(l) = self.logo.as_mut().filter(|l| l.0 == code) { l.1 = img; self.dirty = true; }
    }

    pub fn set_theme(&mut self, t: Theme, now: u64) {
        self.theme = t;
        self.shown_at = now;
        self.opened_at = now;
        if self.deck.card.is_none() {
            let a = self.deck.show(WAITING, now);
            self.apply(a, now);
        }
        self.dirty = true;
    }

    pub fn hover(&mut self, on: bool, now: u64) {
        self.deck.hover(on, now);
        self.dirty |= self.visible();
    }

    /// Клик в координатах картинки, в точках.
    pub fn click(&mut self, x: f32, y: f32, now: u64) -> Click {
        if !self.visible() { return Click::None; }
        let (x, y) = (x - MARGIN, y - MARGIN);
        let zone = match self.theme {
            _ if (x - W + 6.0).hypot(y - 6.0) < 11.0 => Zone::Close,
            _ if self.volume.is_some() && (x - W + 28.0).hypot(y - 6.0) < 11.0 => Zone::Sound,
            Theme::Flap => Flap::zone(x, y),
            Theme::Pixel => Pixel::zone(x, y),
        };
        let c = self.deck.click(zone, now);
        if let Click::Act(a) = c { self.apply(a, now); }
        c
    }
}
