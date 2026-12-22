//! Linux: одно окно X11 (на Wayland - через XWayland), значок по протоколу StatusNotifierItem, звук через системный
//! проигрыватель. Без GTK и Qt. Программой можно управлять и командами: `florentin-planes --quit` и другими.

use crate::{core::*, dock::*, logo, sound, view::*};
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, MenuItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::{randr, shape, xproto::*, Event};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

const VOLUME: i64 = 35;
const ZOOM: std::ops::RangeInclusive<f32> = 0.7..=3.0;
const GLIDE_MS: u64 = 220;
/// Толщина полосы у края, где ждём мышь.
const EDGE: i32 = 6;
const UPDATE_FIRST: Duration = Duration::from_secs(60);
const UPDATE_EVERY: Duration = Duration::from_secs(24 * 3600);

const HELP: &str = "Florentin Planes: a tiny airport board for your desktop

  florentin-planes            start, or show the board if already running
  florentin-planes --last     show the last plane
  florentin-planes --style    switch between split-flap and pixel retro
  florentin-planes --bigger   make the board bigger (--smaller, --reset)
  florentin-planes --sound    sound on or off
  florentin-planes --pause    pause or resume notifications
  florentin-planes --autostart-toggle   start at login or not
  florentin-planes --update   check for updates
  florentin-planes --site     open the live board in a browser
  florentin-planes --quit     quit";

enum Msg {
    Live(Vec<Flight>),
    Last(Option<Flight>),
    Logo(String, Option<Vec<u8>>),
    /// Результат проверки обновлений и просил ли её человек.
    Update(Option<Option<Version>>, bool),
    Cmd(Cmd),
}

enum Req { Last, Logo(String), Update }

#[derive(Clone, Debug, PartialEq)]
enum Cmd { Show, Last, Site, Theme(Theme), Style, Size(i64), Bigger, Smaller, Volume(i64), Mute, Reset, Pause, Autostart, Update, Quit }

impl Cmd {
    fn parse(s: &str) -> Option<Cmd> {
        Some(match s {
            "" | "--show" => Cmd::Show,
            "--last" => Cmd::Last,
            "--site" => Cmd::Site,
            "--style" => Cmd::Style,
            "--bigger" => Cmd::Bigger,
            "--smaller" => Cmd::Smaller,
            "--sound" => Cmd::Mute,
            "--reset" => Cmd::Reset,
            "--pause" => Cmd::Pause,
            "--autostart-toggle" => Cmd::Autostart,
            "--update" => Cmd::Update,
            "--quit" => Cmd::Quit,
            _ => return None,
        })
    }
}

/// Отправляет сообщения в главный поток и будит его.
struct Post { tx: Sender<Msg>, wake: UnixStream }

impl Clone for Post {
    fn clone(&self) -> Self { Post { tx: self.tx.clone(), wake: self.wake.try_clone().expect("wake") } }
}

impl Post {
    fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        let _ = (&self.wake).write(&[1]);
    }
}

pub fn run() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--version" { return println!("{}", env!("CARGO_PKG_VERSION")); }
    let login = arg == "--login"; // запуск из автозапуска: не шуметь, если уже работаем
    let cmd = Cmd::parse(&arg);
    if !login && cmd.is_none() { return println!("{HELP}"); }

    // Уже работает? Передаём команду той копии
    let path = socket();
    if let Ok(mut s) = UnixStream::connect(&path) {
        if !login { let _ = s.write_all(arg.as_bytes()); }
        return;
    }
    if !login && cmd != Some(Cmd::Show) && cmd != Some(Cmd::Last) { return eprintln!("Florentin Planes is not running"); }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path);

    let (tx, rx) = channel();
    let (wake, woken) = UnixStream::pair().expect("socketpair");
    let _ = wake.set_nonblocking(true);
    let _ = woken.set_nonblocking(true);
    let post = Post { tx, wake };
    if let Ok(l) = listener {
        let post = post.clone();
        std::thread::spawn(move || for s in l.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            let mut b = String::new();
            if s.take(64).read_to_string(&mut b).is_ok() {
                if let Some(c) = Cmd::parse(&b) { post.send(Msg::Cmd(c)); }
            }
        });
    }
    let r = App::new(post).and_then(|mut a| {
        if cmd == Some(Cmd::Last) { a.command(Cmd::Last)?; }
        a.run(&rx, woken)
    });
    let _ = std::fs::remove_file(&path);
    if let Err(e) = r {
        eprintln!("Florentin Planes: {e}");
        std::process::exit(1);
    }
}

fn env_dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback))
}

fn runtime() -> PathBuf {
    let d = env_dir("XDG_RUNTIME_DIR", ".cache/florentin-planes");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn socket() -> PathBuf { runtime().join("florentin-planes.sock") }

// ---------------------------------------------------------------- настройки

struct Settings(BTreeMap<String, i64>);

impl Settings {
    fn path() -> PathBuf { env_dir("XDG_CONFIG_HOME", ".config").join("florentin-planes/settings") }
    fn load() -> Self {
        let s = std::fs::read_to_string(Self::path()).unwrap_or_default();
        Settings(s.lines().filter_map(|l| { let (k, v) = l.split_once('=')?; Some((k.into(), v.parse().ok()?)) }).collect())
    }
    fn get(&self, k: &str, default: i64) -> i64 { self.0.get(k).copied().unwrap_or(default) }
    fn set(&mut self, items: &[(&str, i64)]) {
        for (k, v) in items { self.0.insert(k.to_string(), *v); }
        let p = Self::path();
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        let text: String = self.0.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let _ = std::fs::write(p, text);
    }
}

fn autostart_file() -> PathBuf { env_dir("XDG_CONFIG_HOME", ".config").join("autostart/florentin-planes.desktop") }
fn autostart() -> bool { autostart_file().exists() }

fn set_autostart(on: bool) {
    let file = autostart_file();
    if !on { let _ = std::fs::remove_file(file); return; }
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string();
    let exe = exe.trim_end_matches(" (deleted)");
    // Правила кавычек из Desktop Entry Specification
    let quoted: String = exe.chars().flat_map(|c| match c {
        '"' | '`' | '$' | '\\' => vec!['\\', '\\', c],
        '%' => vec!['%', '%'],
        c => vec![c],
    }).collect();
    if let Some(d) = file.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(file, format!(
        "[Desktop Entry]\nType=Application\nName=Florentin Planes\nExec=\"{quoted}\" --login\nTryExec={exe}\nIcon=florentin-planes\nX-GNOME-Autostart-enabled=true\n"));
}

// ---------------------------------------------------------------- программа

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_WORKAREA, _NET_ACTIVE_WINDOW, _NET_WM_STATE, _NET_WM_STATE_FULLSCREEN, _NET_WM_NAME, UTF8_STRING,
        _NET_WM_WINDOW_TYPE, _NET_WM_WINDOW_TYPE_NOTIFICATION, _NET_WM_CM_S0,
    }
}

#[derive(Clone, Copy)]
enum Press {
    None,
    /// Кнопку нажали; пока мышь не сдвинулась, это клик.
    Down { mouse: (i32, i32), win: (i32, i32) },
    Drag { mouse: (i32, i32), win: (i32, i32) },
    /// Тянут за уголок: неподвижный угол, исходное расстояние до него и масштаб.
    Size { pin: (i32, i32), dist: f32, zoom: f32 },
}

struct App {
    c: RustConnection,
    root: Window,
    at: Atoms,
    win: Window,
    gc: Gcontext,
    pix: Option<(Pixmap, u16, u16)>,
    /// Невидимая полоска у края: на Wayland программе не видно мышь, пока та не над её окном.
    strip: Option<Window>,
    strip_at: Option<Area>,
    in_strip: bool,
    cursors: [Cursor; 4],
    shown: Option<Slice>,
    view: View,
    set: Settings,
    start: Instant,
    dpi: f32,
    pos: f32,
    zoom: f32,
    dock: Dock,
    /// Любая точка на мониторе, где живёт табло.
    anchor: (i32, i32),
    press: Press,
    /// Где окно сейчас, если его тащат.
    free: Option<(i32, i32)>,
    /// Откуда и с какого момента доезжает до края после броска.
    glide: Option<(i32, i32, u64)>,
    update: Option<Version>,
    announce: bool,
    player: Option<Child>,
    net: Sender<Req>,
    tray: Option<Handle<Tray>>,
    frames: bool,
    quit: bool,
}

fn distance(a: (i32, i32), b: (i32, i32)) -> f32 { ((a.0 - b.0) as f32).hypot((a.1 - b.1) as f32).max(1.0) }

impl App {
    fn new(post: Post) -> Res<App> {
        let (c, n) = x11rb::connect(None).map_err(|e| format!("no X11 display (on Wayland, XWayland is needed): {e}"))?;
        let screen = c.setup().roots[n].clone();
        let at = Atoms::new(&c)?.reply()?;
        let visual = screen.allowed_depths.iter().filter(|d| d.depth == 32).flat_map(|d| &d.visuals)
            .find(|v| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xFF0000 && v.blue_mask == 0xFF)
            .ok_or("the display has no transparent windows")?.visual_id;
        let map = c.generate_id()?;
        c.create_colormap(ColormapAlloc::NONE, map, screen.root, visual)?;
        let window = |events: EventMask| -> Res<Window> {
            let w = c.generate_id()?;
            let aux = CreateWindowAux::new().override_redirect(1).border_pixel(0).colormap(map).event_mask(events);
            c.create_window(32, w, screen.root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, visual, &aux)?;
            c.change_property8(PropMode::REPLACE, w, at._NET_WM_NAME, at.UTF8_STRING, b"Florentin Planes")?;
            c.change_property8(PropMode::REPLACE, w, AtomEnum::WM_CLASS, AtomEnum::STRING, b"florentin-planes\0florentin-planes\0")?;
            c.change_property32(PropMode::REPLACE, w, at._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, &[at._NET_WM_WINDOW_TYPE_NOTIFICATION])?;
            Ok(w)
        };
        let hover = EventMask::ENTER_WINDOW | EventMask::LEAVE_WINDOW;
        let win = window(hover | EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION)?;
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland");
        let strip = if wayland { Some(window(hover)?) } else { None };
        let gc = c.generate_id()?;
        c.create_gc(gc, win, &CreateGCAux::new().graphics_exposures(0))?;
        // Стандартный курсорный шрифт: рука, крест со стрелками, два уголка
        let font = c.generate_id()?;
        c.open_font(font, b"cursor")?;
        let mut cursors = [0; 4];
        for (cur, glyph) in cursors.iter_mut().zip([60u16, 52, 14, 12]) {
            *cur = c.generate_id()?;
            c.create_glyph_cursor(*cur, font, font, glyph, glyph + 1, 0, 0, 0, 0xFFFF, 0xFFFF, 0xFFFF)?;
        }

        // Масштаб экрана рабочие столы сообщают через Xft.dpi
        let res = c.get_property(false, screen.root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, 0, 1 << 16)?.reply()?.value;
        let dpi = String::from_utf8_lossy(&res).lines().find_map(|l| l.strip_prefix("Xft.dpi:")?.trim().parse::<f32>().ok());

        let set = Settings::load();
        let mut view = View::new(if set.get("Pixel", 0) == 1 { Theme::Pixel } else { Theme::Flap });
        view.volume = Some(set.get("Volume", VOLUME).clamp(0, 100) as f32 / 100.0);
        let (net, rx) = channel();
        let p = post.clone();
        std::thread::Builder::new().stack_size(512 * 1024).spawn(move || network(&rx, &p))?;
        let mut a = App {
            c, root: screen.root, at, win, gc, pix: None, strip, strip_at: None, in_strip: false, cursors, shown: None, view,
            start: Instant::now(), dpi: (dpi.unwrap_or(96.0) / 96.0).clamp(1.0, 4.0), pos: 0.0,
            zoom: (set.get("Zoom", 100) as f32 / 100.0).clamp(*ZOOM.start(), *ZOOM.end()),
            dock: Dock::from_code(set.get("Edge", 0) as u32, set.get("Along", 0) as i32),
            anchor: (set.get("ScreenX", 1) as i32, set.get("ScreenY", 1) as i32),
            press: Press::None, free: None, glide: None, update: None, announce: false, player: None, net, tray: None,
            frames: false, quit: false, set,
        };
        if a.set.get("Ran", 0) == 0 {
            a.set.set(&[("Ran", 1)]);
            set_autostart(true);
            a.show(WAITING)?;
        } else if autostart() {
            set_autostart(true); // программу могли перенести - обновляем путь
        }
        // Панель может запуститься позже нас: значок появится, когда она будет готова
        a.tray = Tray { s: a.tray_state(), post }.assume_sni_available(true).spawn().ok();
        Ok(a)
    }

    fn now(&self) -> u64 { self.start.elapsed().as_millis() as u64 }
    fn scale(&self) -> f32 { self.dpi * self.zoom }

    fn run(&mut self, rx: &Receiver<Msg>, mut woken: UnixStream) -> Res<()> {
        let (mut tick, mut frame) = (Instant::now(), Instant::now());
        self.place_strip()?;
        while !self.quit {
            self.c.flush()?;
            while let Some(e) = self.c.poll_for_event()? { self.event(e)?; }
            let mut junk = [0; 64];
            while woken.read(&mut junk).is_ok_and(|n| n > 0) {}
            while let Ok(m) = rx.try_recv() { self.message(m)?; }
            if tick.elapsed().as_millis() >= CORNER_MS as u128 {
                tick = Instant::now();
                self.tick()?;
            }
            if self.frames && frame.elapsed().as_millis() >= FRAME_MS as u128 {
                frame = Instant::now();
                self.frame()?;
            }
            self.c.flush()?;
            let left = |t: Instant, every: u32| (every as i32 - t.elapsed().as_millis() as i32).max(1);
            let wait = if self.frames { left(frame, FRAME_MS).min(left(tick, CORNER_MS)) } else { left(tick, CORNER_MS) };
            let mut fds = [self.c.stream().as_raw_fd(), woken.as_raw_fd()].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
            unsafe { libc::poll(fds.as_mut_ptr(), 2, wait) };
        }
        self.play(None);
        Ok(())
    }

    fn message(&mut self, m: Msg) -> Res<()> {
        match m {
            Msg::Live(f) => {
                let (now, quiet) = (self.now(), self.fullscreen());
                let a = self.view.deck.poll(f, now, quiet);
                self.act(a);
                // О новой версии говорим один раз и только когда табло свободно
                if self.announce && !quiet && !self.view.deck.paused && self.view.deck.card.is_none() {
                    self.announce = false;
                    if let Some(v) = self.update { self.set.set(&[("ToldUpdate", pack(v))]); }
                    self.show(UPDATE)?;
                }
            }
            Msg::Last(f) => self.show(f.map_or(NO_DATA, |f| Card::Flight { f, past: true }))?,
            Msg::Logo(code, png) => { self.view.set_logo(&code, png); self.pump(); }
            Msg::Update(found, asked) => {
                if let Some(v) = found { self.update = v; }
                match (found, asked) {
                    (Some(Some(_)), true) => self.show(UPDATE)?,
                    (Some(None), true) => self.show(UP_TO_DATE)?,
                    (None, true) => self.show(NO_DATA)?,
                    (Some(Some(v)), false) => self.announce = self.set.get("ToldUpdate", 0) != pack(v),
                    _ => {}
                }
                self.sync_tray();
            }
            Msg::Cmd(c) => self.command(c)?,
        }
        Ok(())
    }

    fn command(&mut self, c: Cmd) -> Res<()> {
        let now = self.now();
        match c {
            Cmd::Show => { let a = self.view.deck.current(now); self.act(a); }
            Cmd::Last => { let _ = self.net.send(Req::Last); }
            Cmd::Site => open(SITE),
            Cmd::Style => return self.command(Cmd::Theme(if self.view.theme == Theme::Flap { Theme::Pixel } else { Theme::Flap })),
            Cmd::Theme(t) => {
                self.set.set(&[("Pixel", (t == Theme::Pixel) as i64)]);
                self.view.set_theme(t, now);
                self.pump();
            }
            Cmd::Size(p) => self.resize_to(p as f32 / 100.0),
            Cmd::Bigger => self.resize_to(self.zoom * 1.15),
            Cmd::Smaller => self.resize_to(self.zoom / 1.15),
            Cmd::Volume(p) => {
                if p > 0 { self.set.set(&[("LastVolume", p)]); }
                self.set.set(&[("Volume", p)]);
                self.view.volume = Some(p as f32 / 100.0);
                self.play(None);
                self.view.try_sound();
                let snd = self.view.sound.take();
                if snd.is_some() { self.play(snd); }
                self.pump();
            }
            Cmd::Mute => {
                let on = self.view.volume.unwrap_or(0.0) > 0.0;
                return self.command(Cmd::Volume(if on { 0 } else { self.set.get("LastVolume", VOLUME) }));
            }
            Cmd::Reset => {
                (self.dock, self.anchor) = (Dock::HOME, (1, 1));
                self.resize_to(1.0);
            }
            Cmd::Pause => { let on = !self.view.deck.paused; self.view.deck.pause(on); }
            Cmd::Autostart => set_autostart(!autostart()),
            // Скачивание - в браузере, руками человека: сама программа ничего не ставит
            Cmd::Update => match self.update {
                Some(v) => open(&updates::page(v)),
                None => { let _ = self.net.send(Req::Update); }
            },
            Cmd::Quit => self.quit = true,
        }
        self.sync_tray();
        Ok(())
    }

    // ------------------------------------------------------------ мышь

    fn event(&mut self, e: Event) -> Res<()> {
        match e {
            Event::Expose(_) => { self.shown = None; self.present()?; }
            Event::EnterNotify(e) if Some(e.event) == self.strip => self.in_strip = true,
            Event::LeaveNotify(e) if Some(e.event) == self.strip => self.in_strip = false,
            Event::EnterNotify(_) => self.hover(true),
            Event::LeaveNotify(e) if e.mode == NotifyMode::NORMAL && matches!(self.press, Press::None) => self.hover(false),
            Event::MotionNotify(e) => self.moved((e.root_x as i32, e.root_y as i32), (e.event_x, e.event_y))?,
            Event::ButtonPress(e) if e.detail == 1 => self.pressed((e.root_x as i32, e.root_y as i32), (e.event_x, e.event_y)),
            Event::ButtonPress(e) if e.detail == 4 || e.detail == 5 => {
                self.set_zoom(self.zoom * if e.detail == 4 { 1.08 } else { 1.0 / 1.08 });
                self.save();
            }
            Event::ButtonRelease(e) if e.detail == 1 => self.released((e.event_x, e.event_y))?,
            _ => {}
        }
        Ok(())
    }

    fn hover(&mut self, on: bool) {
        if self.view.deck.hover == on { return; }
        let now = self.now();
        self.view.hover(on, now);
        self.pump();
    }

    fn spot(&self, p: (i16, i16)) -> (f32, f32) { (p.0 as f32 / self.scale(), p.1 as f32 / self.scale()) }

    fn pressed(&mut self, mouse: (i32, i32), at: (i16, i16)) {
        // Пока выезжает, табло видно не целиком
        if !self.view.visible() || self.pos < 1.0 || self.glide.is_some() { return; }
        let ((x, y), (w, h)) = (self.spot(at), self.size());
        let win = self.dock.place(self.area().0, w, h);
        self.press = if self.view.on_grip(x, y) {
            let (right, bottom) = self.dock.grip();
            let pin = (if right { win.0 } else { win.0 + w }, if bottom { win.1 } else { win.1 + h });
            Press::Size { pin, dist: distance(mouse, pin), zoom: self.zoom }
        } else {
            Press::Down { mouse, win }
        };
    }

    fn moved(&mut self, m: (i32, i32), at: (i16, i16)) -> Res<()> {
        self.hover(true);
        if let Press::Down { mouse, win } = self.press {
            if distance(m, mouse) >= 5.0 * self.dpi { self.press = Press::Drag { mouse, win }; }
        }
        match self.press {
            Press::Drag { mouse, win } => {
                self.free = Some((win.0 + m.0 - mouse.0, win.1 + m.1 - mouse.1));
                self.anchor = m; // табло переезжает на тот монитор, где мышь
                self.present()?;
            }
            Press::Size { pin, dist, zoom } => {
                self.set_zoom(zoom * distance(m, pin) / dist);
                // У нижнего края неподвижен правый угол: левый край едет следом
                if self.dock.edge == Edge::Bottom { self.dock.along = (pin.0 - self.size().0 - self.area().0.l).max(0); }
            }
            _ => {}
        }
        let (x, y) = self.spot(at);
        let (r, b) = self.dock.grip();
        let cur = match self.press {
            Press::Drag { .. } => 1,
            _ if !self.view.on_grip(x, y) && !matches!(self.press, Press::Size { .. }) => 0,
            _ => match (r, b) { (true, true) => 2, _ => 3 },
        };
        self.c.change_window_attributes(self.win, &ChangeWindowAttributesAux::new().cursor(self.cursors[cur]))?;
        Ok(())
    }

    fn released(&mut self, at: (i16, i16)) -> Res<()> {
        match std::mem::replace(&mut self.press, Press::None) {
            Press::Down { .. } => {
                let ((x, y), now) = (self.spot(at), self.now());
                match self.view.click(x, y, now) {
                    Click::Act(_) => self.pump(),
                    Click::Open(url) => open(&url),
                    Click::Last => self.command(Cmd::Last)?,
                    Click::Update => self.command(Cmd::Update)?,
                    Click::Sound => self.command(Cmd::Mute)?,
                    Click::None => {}
                }
            }
            Press::Drag { .. } => {
                if let Some((x, y)) = self.free.take() {
                    let (w, h) = self.size();
                    self.dock = Dock::drop(self.area().0, x, y, w, h);
                    self.glide = Some((x, y, self.now()));
                }
                self.save();
                self.hover(false); // табло могло уехать из-под мыши
                self.view.touch();
                self.pump();
            }
            Press::Size { .. } => self.save(),
            Press::None => {}
        }
        Ok(())
    }

    fn tick(&mut self) -> Res<()> {
        let now = self.now();
        let inside = match self.strip {
            Some(_) => self.in_strip,
            None => {
                let p = self.c.query_pointer(self.root)?.reply()?;
                self.at_edge(p.root_x as i32, p.root_y as i32)
            }
        };
        let inside = inside && !(self.view.deck.card.is_none() && self.fullscreen());
        let a = self.view.deck.corner(inside, now);
        self.act(a);
        if self.view.visible() {
            let a = self.view.deck.tick(now);
            self.act(a);
        }
        self.place_strip()
    }

    fn at_edge(&self, x: i32, y: i32) -> bool {
        let ((v, full), (w, h)) = (self.area(), self.size());
        let thick = (EDGE as f32 * self.dpi) as i32;
        // Дома табло ждёт мышь и в самом углу экрана, даже если его занимает панель
        let corner = self.dock.along == 0 && matches!(self.dock.edge, Edge::Left | Edge::Top)
            && Area { l: full.l, t: full.t, r: full.l + thick, b: full.t + thick }.has(x, y);
        corner || self.dock.zone(v, w, h, thick).has(x, y)
    }

    fn place_strip(&mut self) -> Res<()> {
        let Some(s) = self.strip else { return Ok(()) };
        let (w, h) = self.size();
        let z = self.dock.zone(self.area().0, w, h, (3.0 * self.dpi) as i32);
        if self.strip_at == Some(z) { return Ok(()); }
        self.strip_at = Some(z);
        let aux = ConfigureWindowAux::new().x(z.l).y(z.t).width((z.r - z.l) as u32).height((z.b - z.t) as u32);
        self.c.configure_window(s, &aux)?;
        self.c.map_window(s)?;
        self.c.clear_area(false, s, 0, 0, 0, 0)?;
        Ok(())
    }

    // ------------------------------------------------------------ экран

    fn cards(&self, w: Window, prop: Atom, kind: impl Into<Atom>) -> Vec<u32> {
        self.c.get_property(false, w, prop, kind, 0, 64).ok().and_then(|c| c.reply().ok())
            .and_then(|r| Some(r.value32()?.collect())).unwrap_or_default()
    }

    /// Рабочая область монитора, где живёт табло (или первого, если тот отключили), и весь монитор.
    fn area(&self) -> (Area, Area) {
        let all: Vec<Area> = randr::get_monitors(&self.c, self.root, true).ok().and_then(|c| c.reply().ok()).map(|r| {
            r.monitors.iter().map(|m| Area { l: m.x as i32, t: m.y as i32, r: m.x as i32 + m.width as i32, b: m.y as i32 + m.height as i32 }).collect()
        }).unwrap_or_default();
        let s = &self.c.setup().roots[0];
        let full = all.iter().find(|m| m.has(self.anchor.0, self.anchor.1)).or(all.first()).copied()
            .unwrap_or(Area { l: 0, t: 0, r: s.width_in_pixels as i32, b: s.height_in_pixels as i32 });
        let work = self.cards(self.root, self.at._NET_WORKAREA, AtomEnum::CARDINAL);
        let v = match work[..] {
            [x, y, w, h, ..] => Area {
                l: full.l.max(x as i32), t: full.t.max(y as i32), r: full.r.min((x + w) as i32), b: full.b.min((y + h) as i32),
            },
            _ => full,
        };
        // Рабочая область общая на все мониторы; если на этом она вышла странной, берём монитор целиком
        let ok = v.r - v.l > (full.r - full.l) / 2 && v.b - v.t > (full.b - full.t) / 2;
        (if ok { v } else { full }, full)
    }

    /// Полноэкранная игра, видео или презентация - не лезем.
    fn fullscreen(&self) -> bool {
        let Some(&w) = self.cards(self.root, self.at._NET_ACTIVE_WINDOW, AtomEnum::WINDOW).first() else { return false };
        w != 0 && self.cards(w, self.at._NET_WM_STATE, AtomEnum::ATOM).contains(&self.at._NET_WM_STATE_FULLSCREEN)
    }

    /// Размер табло вместе с полями, в пикселях.
    fn size(&self) -> (i32, i32) {
        let k = self.scale();
        let h = if self.view.canvas.w > 0 { self.view.height } else { 130.0 };
        (((W + MARGIN * 2.0) * k).ceil() as i32, ((h + MARGIN * 2.0) * k).ceil() as i32)
    }

    fn act(&mut self, a: Act) {
        if a == Act::None { return; }
        let now = self.now();
        self.view.apply(a, now);
        self.pump();
    }

    fn show(&mut self, card: Card) -> Res<()> {
        let now = self.now();
        let a = self.view.deck.show(card, now);
        self.act(a);
        Ok(())
    }

    /// Завести кадры, если есть что рисовать, и попросить недостающий логотип.
    fn pump(&mut self) {
        if let Some(code) = self.view.wants_logo() { let _ = self.net.send(Req::Logo(code)); }
        if self.view.visible() || self.view.animating(self.now()) { self.frames = true; }
    }

    fn frame(&mut self) -> Res<()> {
        let now = self.now();
        self.view.grip = Some(self.dock.grip());
        if self.glide.is_some_and(|g| now >= g.2 + GLIDE_MS) { self.glide = None; }
        match self.view.step(now, self.scale()) {
            Step::Hidden => {
                (self.frames, self.glide, self.shown) = (false, None, None);
                self.c.unmap_window(self.win)?;
                if let Some((p, ..)) = self.pix.take() { self.c.free_pixmap(p)?; }
            }
            Step::Draw { pos } => {
                self.pos = pos;
                if let Some(s) = self.view.sound.take() { self.play(Some(s)); }
                self.upload()?;
                self.present()?;
                if !self.view.animating(now) && self.glide.is_none() { self.frames = false; }
            }
        }
        Ok(())
    }

    /// Картинка - в память X-сервера, кусками: большой запрос он может не принять.
    fn upload(&mut self) -> Res<()> {
        let c = &self.view.canvas;
        let (w, h) = (c.w as u16, c.h as u16);
        if self.pix.is_none_or(|p| (p.1, p.2) != (w, h)) {
            if let Some((p, ..)) = self.pix.take() { self.c.free_pixmap(p)?; }
            let p = self.c.generate_id()?;
            self.c.create_pixmap(32, p, self.win, w, h)?;
            self.pix = Some((p, w, h));
        }
        let Some((p, ..)) = self.pix else { return Ok(()) };
        let rows = (200_000 / (c.w * 4)).max(1);
        let big = self.c.setup().image_byte_order == ImageOrder::MSB_FIRST;
        for (i, part) in c.px.chunks(rows * c.w).enumerate() {
            let bytes: Vec<u8> = part.iter().flat_map(|p| if big { p.to_be_bytes() } else { p.to_le_bytes() }).collect();
            self.c.put_image(ImageFormat::Z_PIXMAP, p, self.gc, w, (part.len() / c.w) as u16, 0, (i * rows) as i16, 0, 32, &bytes)?;
        }
        Ok(())
    }

    fn present(&mut self) -> Res<()> {
        let Some((p, w, h)) = self.pix else { return Ok(()) };
        let (w, h) = (w as i32, self.size().1.min(h as i32));
        let area = self.area().0;
        let s = if let Some((x, y)) = self.free {
            Slice { x, y, sx: 0, sy: 0, w, h }
        } else if let Some((x0, y0, at)) = self.glide {
            let (x, y) = self.dock.place(area, w, h);
            let q = 1.0 - (self.now().saturating_sub(at) as f32 / GLIDE_MS as f32).min(1.0);
            let go = |a: i32, b: i32| b + ((a - b) as f32 * q * q * q) as i32;
            Slice { x: go(x0, x), y: go(y0, y), sx: 0, sy: 0, w, h }
        } else {
            self.dock.slide(area, w, h, self.pos)
        };
        if self.shown != Some(s) {
            let aux = ConfigureWindowAux::new().x(s.x).y(s.y).width(s.w as u32).height(s.h as u32).stack_mode(StackMode::ABOVE);
            self.c.configure_window(self.win, &aux)?;
        }
        // Без композитора прозрачности нет: вырезаем форму окна по непрозрачным пикселям
        if self.c.get_selection_owner(self.at._NET_WM_CM_S0)?.reply()?.owner == 0 && self.strip.is_none() {
            let r = outline(&self.view.canvas, h as usize);
            shape::rectangles(&self.c, shape::SO::SET, shape::SK::BOUNDING, ClipOrdering::YX_BANDED, self.win, -s.sx as i16, -s.sy as i16, &r)?;
        }
        if self.shown.is_none() { self.c.map_window(self.win)?; }
        self.shown = Some(s);
        self.c.copy_area(p, self.win, self.gc, s.sx as i16, s.sy as i16, 0, 0, s.w as u16, s.h as u16)?;
        Ok(())
    }

    // ------------------------------------------------------------ размер, место, звук

    /// Не меньше читаемого и не больше экрана, даже раскрытым.
    fn set_zoom(&mut self, z: f32) {
        let (v, m) = (self.area().0, MARGIN * 2.0);
        let fit = ((v.r - v.l) as f32 / (W + m)).min((v.b - v.t) as f32 / (self.view.full_height() + m)) / self.dpi;
        self.zoom = z.min(fit).clamp(*ZOOM.start(), *ZOOM.end());
        self.view.touch();
        self.pump();
    }

    /// Размер из меню: применить, запомнить и сразу показать, что получилось.
    fn resize_to(&mut self, z: f32) {
        self.set_zoom(z);
        self.save();
        let now = self.now();
        let a = if self.view.visible() { Act::Redraw } else { self.view.deck.current(now) };
        self.act(a);
    }

    fn save(&mut self) {
        let (z, d, p) = (self.zoom, self.dock, self.anchor);
        self.set.set(&[("Zoom", (z * 100.0).round() as i64), ("Edge", d.code() as i64), ("Along", d.along as i64), ("ScreenX", p.0 as i64), ("ScreenY", p.1 as i64)]);
        self.sync_tray();
    }

    /// Проиграть звук, оборвав прежний; None - тишина. Играет то, что есть в системе.
    fn play(&mut self, snd: Option<(Vec<i16>, u32)>) {
        if let Some(mut p) = self.player.take() { let _ = p.kill(); let _ = p.wait(); }
        let Some((pcm, rate)) = snd else { return };
        let file = runtime().join("florentin-planes.wav");
        if std::fs::write(&file, sound::wav(&pcm, rate)).is_err() { return; }
        for (cmd, args) in [("pw-play", &[][..]), ("paplay", &[]), ("aplay", &["-q"])] {
            let p = Command::new(cmd).args(args).arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            if let Ok(p) = p { self.player = Some(p); return; }
        }
    }

    fn tray_state(&self) -> State {
        State {
            theme: self.view.theme, size: (self.zoom * 100.0).round() as i64, paused: self.view.deck.paused, auto: autostart(),
            volume: (self.view.volume.unwrap_or(0.0) * 100.0).round() as i64, update: self.update,
        }
    }

    fn sync_tray(&self) {
        let s = self.tray_state();
        if let Some(t) = &self.tray { t.update(|t| t.s = s); }
    }
}

/// Непрозрачная часть картинки строками; одинаковые соседние строки склеены.
fn outline(c: &crate::canvas::Canvas, h: usize) -> Vec<Rectangle> {
    let mut out: Vec<Rectangle> = vec![];
    for (y, row) in c.px.chunks(c.w).take(h).enumerate() {
        let solid = |p: &u32| p >> 24 >= 200;
        let (Some(a), Some(b)) = (row.iter().position(solid), row.iter().rposition(solid)) else { continue };
        let (x, width) = (a as i16, (b - a + 1) as u16);
        match out.last_mut() {
            Some(r) if r.x == x && r.width == width && r.y as usize + r.height as usize == y => r.height += 1,
            _ => out.push(Rectangle { x, y: y as i16, width, height: 1 }),
        }
    }
    out
}

fn pack(v: Version) -> i64 { (v.0 << 20 | (v.1 & 0x3FF) << 10 | v.2 & 0x3FF) as i64 }

fn open(url: &str) {
    if let Ok(mut p) = Command::new("xdg-open").arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        std::thread::spawn(move || p.wait()); // иначе останется зомби
    }
}

// ---------------------------------------------------------------- значок

#[derive(Clone)]
struct State { theme: Theme, size: i64, volume: i64, paused: bool, auto: bool, update: Option<Version> }

struct Tray { s: State, post: Post }

impl Tray {
    fn item(&self, label: impl Into<String>, c: Cmd) -> MenuItem<Tray> {
        StandardItem { label: label.into(), activate: Box::new(move |t: &mut Tray| t.post.send(Msg::Cmd(c.clone()))), ..Default::default() }.into()
    }
    fn check(&self, label: &str, on: bool, c: Cmd) -> MenuItem<Tray> {
        CheckmarkItem { label: label.into(), checked: on, activate: Box::new(move |t: &mut Tray| t.post.send(Msg::Cmd(c.clone()))), ..Default::default() }.into()
    }
    fn radio(&self, now: i64, items: &[(&str, i64)], make: fn(i64) -> Cmd) -> MenuItem<Tray> {
        let values: Vec<i64> = items.iter().map(|i| i.1).collect();
        RadioGroup {
            selected: values.iter().position(|v| *v == now).unwrap_or(usize::MAX),
            select: Box::new(move |t: &mut Tray, i| if let Some(v) = values.get(i) { t.post.send(Msg::Cmd(make(*v))) }),
            options: items.iter().map(|i| RadioItem { label: i.0.into(), ..Default::default() }).collect(),
        }.into()
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String { "florentin-planes".into() }
    fn title(&self) -> String { "Florentin Planes".into() }
    fn activate(&mut self, _x: i32, _y: i32) { self.post.send(Msg::Cmd(Cmd::Show)); }
    fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool { true }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        [22usize, 32, 48].into_iter().map(|n| {
            let mut c = crate::canvas::Canvas::new(n, n);
            let k = n as f32;
            c.round(0.0, 0.0, k, k, k * 0.22, 0xFF111111);
            c.poly(&crate::flap::plane(k / 2.0, k / 2.0, k / 30.0), 0xFFF5C518);
            // Протокол ждёт байты A, R, G, B
            ksni::Icon { width: n as i32, height: n as i32, data: c.px.iter().flat_map(|p| p.to_be_bytes()).collect() }
        }).collect()
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let s = &self.s;
        let sub = |label: &str, item| SubMenu { label: label.into(), submenu: vec![item], ..Default::default() }.into();
        vec![
            self.item("Show the board", Cmd::Show),
            self.item("Last plane", Cmd::Last),
            self.item("Open live board", Cmd::Site),
            MenuItem::Separator,
            self.radio((s.theme == Theme::Pixel) as i64, &[("Style: split-flap", 0), ("Style: pixel retro", 1)],
                |v| Cmd::Theme(if v == 1 { Theme::Pixel } else { Theme::Flap })),
            MenuItem::Separator,
            sub("Size", self.radio(s.size, &[("75%", 75), ("100%", 100), ("125%", 125), ("150%", 150), ("200%", 200)], Cmd::Size)),
            sub("Sound", self.radio(s.volume, &[("Off", 0), ("Quiet", 15), ("Medium", 35), ("Loud", 100)], Cmd::Volume)),
            self.item("Reset size and position", Cmd::Reset),
            MenuItem::Separator,
            self.check("Pause notifications", s.paused, Cmd::Pause),
            self.check("Start at login", s.auto, Cmd::Autostart),
            MenuItem::Separator,
            self.item(match s.update {
                Some(v) => format!("Get version {}.{}.{}...", v.0, v.1, v.2),
                None => format!("Check for updates ({})", env!("CARGO_PKG_VERSION")),
            }, Cmd::Update),
            self.item("Quit", Cmd::Quit),
        ]
    }
}

// ---------------------------------------------------------------- сеть

fn network(rx: &Receiver<Req>, post: &Post) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent(concat!("FlorentinPlanes/", env!("CARGO_PKG_VERSION")))
        .build().into();
    let get = |url: &str| -> Option<Vec<u8>> {
        let mut r = agent.get(url).call().ok()?;
        (r.status() == 200).then_some(())?;
        r.body_mut().with_config().limit(2_000_000).read_to_vec().ok()
    };
    let base = api_base();
    let check = |asked| post.send(Msg::Update(get(&updates::url()).and_then(|b| updates::newer(&b, updates::current())), asked));
    let (mut next, mut next_update) = (Instant::now(), Instant::now() + UPDATE_FIRST);
    loop {
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(Req::Last) => {
                let f = get(&format!("{base}/flights/history")).and_then(|b| parse(&b));
                post.send(Msg::Last(f.and_then(|v| v.into_iter().next())));
            }
            Ok(Req::Logo(code)) => {
                let png = logo::urls(&code).iter().find_map(|u| get(u));
                post.send(Msg::Logo(code, png));
            }
            Ok(Req::Update) => { check(true); next_update = Instant::now() + UPDATE_EVERY; }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            Err(_) => {
                let live = get(&format!("{base}/flights")).and_then(|b| parse(&b));
                next = Instant::now() + Duration::from_millis(if live.is_some() { POLL_MS } else { POLL_ERROR_MS } as u64);
                if let Some(v) = live { post.send(Msg::Live(v)); }
                if Instant::now() >= next_update { check(false); next_update = Instant::now() + UPDATE_EVERY; }
            }
        }
    }
}
