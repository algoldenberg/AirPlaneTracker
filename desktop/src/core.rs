//! Данные: разбор ответа API, очередь карточек и тексты для табло.

use crate::names;
use serde_json::Value;
use std::collections::VecDeque;

pub const DEFAULT_API: &str = "https://roshpinaoverhead.online/api";
pub const SITE: &str = "https://roshpinaoverhead.online";

pub const POLL_MS: u32 = 5_000;
pub const POLL_ERROR_MS: u32 = 30_000;
const SHOW_MS: u64 = 10_000;
const AFTER_HOVER_MS: u64 = 3_000;
/// Сколько табло висит после того, как мышь ушла из угла.
const AFTER_CORNER_MS: u64 = 1_200;
/// Рейс, пропавший из выдачи дольше чем на это время, считается новым (уход на второй круг).
const FORGET_MS: u64 = 10 * 60_000;
const QUEUE_MAX: usize = 3;

pub fn api_base() -> String {
    std::env::var("FLORENTIN_API").unwrap_or_else(|_| DEFAULT_API.into())
}

/// Номер версии: сравнивается как числа.
pub type Version = (u32, u32, u32);

#[cfg_attr(not(windows), allow(dead_code))]
pub mod updates {
    use super::{Value, Version};

    const RELEASES: &str = "https://api.github.com/repos/algoldenberg/AirPlaneTracker/releases?per_page=20";
    /// В репозитории могут выходить и другие релизы (сайт, бот) - наши с этой приставкой.
    const TAG: &str = "desktop-v";

    pub fn url() -> String { std::env::var("FLORENTIN_UPDATES").unwrap_or_else(|_| RELEASES.into()) }

    /// Страница релиза. Собирается из чисел, а не берётся из ответа сервера.
    pub fn page(v: Version) -> String {
        format!("https://github.com/algoldenberg/AirPlaneTracker/releases/tag/{TAG}{}.{}.{}", v.0, v.1, v.2)
    }

    pub fn version(s: &str) -> Option<Version> {
        let mut p = s.split('.').map(|x| x.parse().ok());
        let v = (p.next()??, p.next()??, p.next()??);
        p.next().is_none().then_some(v)
    }

    pub fn current() -> Version { version(env!("CARGO_PKG_VERSION")).unwrap_or_default() }

    /// None - ответ не разобрать; Some(None) - новее ничего нет.
    pub fn newer(body: &[u8], than: Version) -> Option<Option<Version>> {
        let v: Value = serde_json::from_slice(body).ok()?;
        let yes = |r: &Value, k: &str| r.get(k).and_then(Value::as_bool).unwrap_or(false);
        Some(v.as_array()?.iter()
            .filter(|r| !yes(r, "draft") && !yes(r, "prerelease"))
            .filter_map(|r| version(r.get("tag_name")?.as_str()?.strip_prefix(TAG)?))
            .max().filter(|v| *v > than))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flight {
    pub id: String,
    pub callsign: String,
    pub airline: String,
    pub aircraft: String,
    pub registration: String,
    pub origin: String,
    pub destination: String,
    pub altitude_ft: Option<f64>,
    pub speed_kts: Option<f64>,
    pub heading: Option<f64>,
    pub vertical_fpm: Option<f64>,
    pub updated_at: String,
}

pub fn parse(body: &[u8]) -> Option<Vec<Flight>> {
    let v: Value = serde_json::from_slice(body).ok()?;
    Some(v.get("flights")?.as_array()?.iter().filter_map(flight).collect())
}

fn flight(v: &Value) -> Option<Flight> {
    let s = |k: &str| match v.get(k).and_then(Value::as_str) {
        Some("—") | Some("N/A") | None => String::new(),
        Some(x) => x.trim().chars().take(40).collect(),
    };
    let n = |k: &str| v.get(k).and_then(Value::as_f64);
    let callsign = s("callsign");
    let mut airline = s("airline_icao");
    // Позывной ELY5422 начинается с кода авиакомпании. Он точнее поля airline_icao: то бывает пустым,
    // а у рейсов на арендованных самолётах указывает на владельца борта (AIZ310 - это Arkia, а не GBG).
    if callsign.as_bytes().get(3).is_some_and(u8::is_ascii_digit) {
        if let Some(c) = callsign.get(..3).filter(|c| crate::logo::valid(c)) {
            if airline.is_empty() || names::airline(c).is_some() { airline = c.into(); }
        }
    }
    let f = Flight {
        id: s("id"),
        callsign,
        airline,
        aircraft: s("aircraft"),
        registration: s("registration"),
        origin: s("origin"),
        destination: s("destination"),
        altitude_ft: n("altitude_ft"),
        speed_kts: n("speed_kts"),
        heading: n("heading_deg"),
        vertical_fpm: n("vertical_speed"),
        updated_at: s("updated_at"),
    };
    (!f.id.is_empty()).then_some(f)
}

impl Flight {
    pub fn or_unknown(code: &str) -> String {
        if code.is_empty() { "???".into() } else { code.to_uppercase() }
    }
    fn plane(&self) -> &str {
        names::aircraft(&self.aircraft).unwrap_or(&self.aircraft)
    }
    /// Ссылка собирается только из букв и цифр: дальше она уходит в системный «открыть».
    fn url(&self) -> String {
        let clean = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
        let (cs, id) = (clean(&self.callsign), clean(&self.id));
        if cs.is_empty() { SITE.into() } else { format!("https://www.flightradar24.com/{cs}/{id}") }
    }
    fn rows(&self) -> Vec<(&'static str, String)> {
        let or_dash = |s: &str| if s.is_empty() { "-".to_string() } else { s.to_uppercase() };
        let two = |v: Option<f64>, f: &dyn Fn(f64) -> String| v.map_or_else(|| "-".into(), f);
        let vs = self.vertical_fpm.unwrap_or(0.0);
        vec![
            ("FROM", names::airport(&self.origin).map_or_else(|| Self::or_unknown(&self.origin), Into::into)),
            ("AIRLINE", or_dash(names::airline(&self.airline).unwrap_or(&self.airline))),
            ("AIRCRAFT", or_dash(self.plane())),
            ("TAIL NO.", or_dash(&self.registration)),
            ("ALTITUDE", two(self.altitude_ft, &|a| format!("{:.0} M  {:.0} FT", a * 0.3048, a))),
            ("SPEED", two(self.speed_kts, &|k| format!("{:.0} KM/H  {:.0} KT", k * 1.852, k))),
            (if vs > 0.0 { "CLIMB" } else { "DESCENT" }, two(self.vertical_fpm, &|v| format!("{:.1} M/S", v.abs() * 0.00508))),
            ("HEADING", two(self.heading, &|d| format!("{:03.0} {}", d, compass(d)))),
        ]
    }
}

fn compass(deg: f64) -> &'static str {
    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][((deg / 45.0).round() as i64).rem_euclid(8) as usize]
}

// ---------------------------------------------------------------- карточка

#[derive(Clone, Debug, PartialEq)]
pub enum Card {
    Flight { f: Flight, past: bool },
    Words(&'static str, &'static str),
}

pub const WAITING: Card = Card::Words("WAITING", "FOR PLANES");
pub const UPDATE: Card = Card::Words("UPDATE", "AVAILABLE");
#[cfg_attr(not(windows), allow(dead_code))]
pub const UP_TO_DATE: Card = Card::Words("UP TO DATE", env!("CARGO_PKG_VERSION"));
pub const NO_DATA: Card = Card::Words("NO DATA", "TRY LATER");

/// То, что стиль должен показать; слова - заглавная латиница, цифры и немного знаков.
#[derive(Clone, PartialEq, Debug)]
pub enum Top {
    Flight { callsign: String, kind: String, from: String, to: String },
    Words(&'static str, &'static str),
}

impl Card {
    pub fn top(&self) -> Top {
        match self {
            Card::Words(a, b) => Top::Words(a, b),
            Card::Flight { f, .. } => Top::Flight {
                callsign: if f.callsign.is_empty() { "??????".into() } else { f.callsign.to_uppercase().chars().take(8).collect() },
                kind: f.aircraft.to_uppercase().chars().take(4).collect(),
                from: Flight::or_unknown(&f.origin).chars().take(3).collect(),
                to: Flight::or_unknown(&f.destination).chars().take(3).collect(),
            },
        }
    }
    pub fn rows(&self) -> Vec<(&'static str, String)> {
        match self {
            Card::Flight { f, past } => {
                let mut r = f.rows();
                if let (true, Some(t)) = (*past, f.updated_at.get(11..16)) { r[7] = ("SEEN AT", t.into()); }
                r
            }
            _ => vec![],
        }
    }
    pub fn airline(&self) -> Option<&str> {
        match self { Card::Flight { f, .. } if crate::logo::valid(&f.airline) => Some(&f.airline), _ => None }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { None, Show, Redraw, Hide }

/// Куда попал клик; геометрию знает стиль.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone { Close, Sound, Board, Link, Nothing }

#[derive(Clone, PartialEq, Debug)]
pub enum Click { None, Act(Act), Open(String), Last, Update, Sound }

#[derive(Default)]
pub struct Deck {
    pub card: Option<Card>,
    pub expanded: bool,
    pub paused: bool,
    pub hover: bool,
    /// Сколько проверок подряд мышь стоит в углу.
    in_corner: u8,
    deadline: u64,
    live: Vec<Flight>,
    queue: VecDeque<Flight>,
    seen: Vec<(String, u64)>,
}

impl Deck {
    /// Новая порция данных. `quiet` - сейчас показывать нельзя (полный экран, презентация).
    pub fn poll(&mut self, flights: Vec<Flight>, now: u64, quiet: bool) -> Act {
        let mut act = Act::None;
        self.seen.retain(|(_, t)| now.saturating_sub(*t) < FORGET_MS);
        for f in &flights {
            if let Some(Card::Flight { f: cur, past: false }) = &mut self.card {
                if cur.id == f.id {
                    let same = Flight { updated_at: cur.updated_at.clone(), ..f.clone() };
                    if *cur != same { act = Act::Redraw; }
                    *cur = f.clone();
                }
            }
            if let Some(s) = self.seen.iter_mut().find(|s| s.0 == f.id) {
                s.1 = now;
                continue;
            }
            self.seen.push((f.id.clone(), now));
            if self.paused || quiet { continue; }
            if self.queue.len() == QUEUE_MAX { self.queue.pop_front(); }
            self.queue.push_back(f.clone());
        }
        self.live = flights;
        // «Жду самолёты» сразу уступает место настоящему рейсу
        if matches!(self.card, None | Some(Card::Words(..))) {
            match self.next(now) { Act::None => act, a => a }
        } else { act }
    }

    fn next(&mut self, now: u64) -> Act {
        match self.queue.pop_front() {
            Some(f) => self.show(Card::Flight { f, past: false }, now),
            None => Act::None,
        }
    }

    pub fn show(&mut self, card: Card, now: u64) -> Act {
        self.card = Some(card);
        self.expanded = false;
        self.deadline = now + SHOW_MS;
        Act::Show
    }

    /// Мышь в левом верхнем углу экрана: самолёт, который сейчас над домом, либо «жду самолёты».
    pub fn corner(&mut self, inside: bool, now: u64) -> Act {
        self.in_corner = if inside { self.in_corner.saturating_add(1) } else { 0 };
        // Вторая проверка подряд: мышь остановилась в углу, а не пролетела мимо
        if self.in_corner == 2 && self.card.is_none() {
            self.current(now);
            self.deadline = now + AFTER_CORNER_MS;
            return Act::Show;
        }
        if inside { self.deadline = self.deadline.max(now + AFTER_CORNER_MS); }
        Act::None
    }

    /// Что происходит сейчас: рейс над домом или ожидание.
    pub fn current(&mut self, now: u64) -> Act {
        let card = match self.live.first() {
            Some(f) => Card::Flight { f: f.clone(), past: false },
            None => WAITING,
        };
        self.show(card, now)
    }

    pub fn tick(&mut self, now: u64) -> Act {
        if self.card.is_none() || self.hover || now < self.deadline { return Act::None; }
        self.close(now)
    }

    fn close(&mut self, now: u64) -> Act {
        self.card = None;
        self.hover = false;
        match self.next(now) { Act::None => Act::Hide, a => a }
    }

    pub fn pause(&mut self, on: bool) {
        self.paused = on;
        if on { self.queue.clear(); }
    }

    pub fn hover(&mut self, on: bool, now: u64) {
        if self.hover && !on {
            let more = if matches!(self.card, Some(Card::Words(..))) { AFTER_CORNER_MS } else { AFTER_HOVER_MS };
            self.deadline = self.deadline.max(now + more);
        }
        self.hover = on;
    }

    pub fn click(&mut self, zone: Zone, now: u64) -> Click {
        match (zone, &self.card) {
            (Zone::Sound, Some(_)) => Click::Sound,
            (Zone::Close, Some(_)) => Click::Act(self.close(now)),
            (Zone::Link, Some(Card::Flight { f, .. })) if self.expanded => Click::Open(f.url()),
            (Zone::Board, Some(Card::Flight { .. })) => {
                self.expanded = !self.expanded;
                self.deadline = now + SHOW_MS;
                Click::Act(Act::Redraw)
            }
            (Zone::Board, Some(c)) if *c == UPDATE => Click::Update,
            (Zone::Board, Some(Card::Words(..))) => Click::Last,
            _ => Click::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: &str = r#"{"count":1,"flights":[{"id":"43142123","callsign":"HYM457","airline_icao":"HYM","aircraft":"A320",
      "registration":"YR-BEE","origin":"RMO","destination":"TLV","altitude_ft":1675,"speed_kts":174,"heading_deg":121,
      "vertical_speed":-960,"on_ground":false,"updated_at":"2026-12-21T22:46:07.039045+02:00"}],"updated_at":"x"}"#;

    fn f(id: &str) -> Flight { Flight { id: id.into(), ..Default::default() } }

    #[test]
    fn parses_live_payload() {
        let v = parse(LIVE.as_bytes()).unwrap();
        let c = Card::Flight { f: v[0].clone(), past: true };
        let r: Vec<_> = c.rows().into_iter().map(|r| r.1).collect();
        assert_eq!(r, ["CHISINAU", "HISKY", "AIRBUS A320", "YR-BEE", "511 M  1675 FT", "322 KM/H  174 KT", "4.9 M/S", "22:46"]);
        assert_eq!(v[0].url(), "https://www.flightradar24.com/HYM457/43142123");
        assert_eq!(c.airline(), Some("HYM"));
        assert!(parse(br#"{"count":0,"flights":[],"updated_at":null}"#).unwrap().is_empty());
        assert!(parse(b"<html>502</html>").is_none());
    }

    #[test]
    fn airline_from_callsign() {
        let air = |cs: &str, a: &str| {
            let j = format!(r#"{{"flights":[{{"id":"a","callsign":"{cs}","airline_icao":"{a}"}}]}}"#);
            parse(j.as_bytes()).unwrap()[0].airline.clone()
        };
        assert_eq!(air("ELY5422", ""), "ELY");
        assert_eq!(air("AIZ310", "GBG"), "AIZ");
        assert_eq!(air("WMT621", "WZZ"), "WZZ"); // незнакомый код в позывном не перебивает сервер
        for private in ["4XCUZ", "N123AB", "OEIXX", "—", "", "ШШШ1"] { assert_eq!(air(private, ""), "", "{private}"); }
    }

    #[test]
    fn hidden_flight() {
        let v = parse(r#"{"flights":[{"id":"a","callsign":"—","airline_icao":"../","origin":"","destination":null}]}"#.as_bytes()).unwrap();
        let c = Card::Flight { f: v[0].clone(), past: false };
        assert_eq!(c.top(), Top::Flight { callsign: "??????".into(), kind: "".into(), from: "???".into(), to: "???".into() });
        assert_eq!(c.airline(), None);
        assert_eq!(v[0].url(), SITE);
    }

    #[test]
    fn shows_each_flight_once_and_queues() {
        let mut d = Deck::default();
        assert_eq!(d.poll(vec![f("1"), f("2")], 0, false), Act::Show);
        assert_eq!(d.poll(vec![f("1"), f("2")], 5_000, false), Act::None);
        assert_eq!(d.tick(9_999), Act::None);
        assert_eq!(d.tick(10_000), Act::Show); // второй из очереди
        assert_eq!(d.tick(20_000), Act::Hide);
        assert_eq!(d.poll(vec![f("1")], 25_000, false), Act::None);
        assert_eq!(d.poll(vec![f("1")], 25_000 + FORGET_MS, false), Act::Show);
    }

    #[test]
    fn hover_expand_quiet_pause() {
        let mut d = Deck::default();
        assert_eq!(d.poll(vec![f("q")], 0, true), Act::None);
        assert_eq!(d.poll(vec![f("q")], 5_000, false), Act::None); // пропущенный не догоняет
        d.poll(vec![f("1")], 10_000, false);
        d.hover(true, 11_000);
        assert_eq!(d.tick(60_000), Act::None);
        assert_eq!(d.click(Zone::Board, 60_000), Click::Act(Act::Redraw));
        assert!(d.expanded);
        d.hover(false, 61_000);
        assert_eq!(d.tick(69_900), Act::None);
        assert_eq!(d.tick(70_000), Act::Hide);
        d.pause(true);
        assert_eq!(d.poll(vec![f("2")], 130_000, false), Act::None);
    }

    #[test]
    fn corner_peeks_and_leaves() {
        let mut d = Deck::default();
        assert_eq!(d.corner(true, 0), Act::None); // пролетающую мышь не считаем
        assert_eq!(d.corner(true, 200), Act::Show);
        assert_eq!(d.card, Some(WAITING));
        assert_eq!(d.corner(true, 5_000), Act::None);
        assert_eq!(d.tick(5_100), Act::None); // мышь ещё в углу
        d.corner(false, 5_200);
        assert_eq!(d.tick(6_200), Act::Hide);
        d.corner(true, 6_800);
        d.corner(true, 7_000);
        assert_eq!(d.click(Zone::Close, 7_100), Click::Act(Act::Hide));
        assert_eq!(d.corner(true, 7_200), Act::None); // закрыли крестиком - не выскакивает, пока не уйдём из угла
        d.corner(false, 7_300);
        d.poll(vec![f("1")], 8_000, true);
        d.corner(true, 8_100);
        d.corner(true, 8_300);
        assert!(matches!(d.card, Some(Card::Flight { .. }))); // над домом кто-то есть
        // настоящий рейс вытесняет ожидание
        let mut d = Deck::default();
        d.corner(true, 0);
        d.corner(true, 50);
        assert_eq!(d.poll(vec![f("1")], 100, false), Act::Show);
    }

    #[test]
    fn finds_updates() {
        use updates::*;
        let b = br#"[{"tag_name":"v9.0.0"},{"tag_name":"desktop-v0.10.0"},{"tag_name":"desktop-v0.9.1"},
            {"tag_name":"desktop-v2.0.0","draft":true},{"tag_name":"desktop-v3.0.0","prerelease":true},{"tag_name":"desktop-v4.0/../x"}]"#;
        assert_eq!(newer(b, (0, 9, 1)), Some(Some((0, 10, 0))));
        assert_eq!(newer(b, (0, 10, 0)), Some(None));
        assert_eq!(newer(b"[]", (0, 4, 0)), Some(None));
        assert_eq!(newer(br#"{"message":"API rate limit exceeded"}"#, (0, 4, 0)), None);
        assert!(current() > (0, 0, 0));
        assert!(page((0, 5, 0)).ends_with("/desktop-v0.5.0"));
    }

    #[test]
    fn live_update_redraws() {
        let mut d = Deck::default();
        d.poll(vec![f("1")], 0, false);
        let mut g = f("1");
        g.altitude_ft = Some(1500.0);
        assert_eq!(d.poll(vec![g.clone()], 5_000, false), Act::Redraw);
        g.updated_at = "later".into();
        assert_eq!(d.poll(vec![g], 10_000, false), Act::None);
    }

    #[test]
    fn board_fits_and_has_glyphs() {
        for s in names::all() {
            assert!(s.chars().count() <= 18, "{s}");
            assert!(s.to_uppercase().chars().all(crate::pixel::has), "{s}");
        }
        assert_eq!(compass(121.0), "SE");
        assert_eq!(compass(359.0), "N");
    }
}
