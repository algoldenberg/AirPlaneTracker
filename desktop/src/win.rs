//! Windows: одно layered-окно, WinHTTP, иконка в трее. Без webview и рантаймов.
//! Картинка существует только пока табло на экране.

use crate::{core::*, dock::*, logo, sound, view::*};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::System::{LibraryLoader::GetModuleHandleW, Registry::*, SystemInformation::GetTickCount64, Threading::*};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::{HiDpi::GetDpiForWindow, Shell::*, WindowsAndMessaging::*};

const WM_DATA: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_MOUSELEAVE_: u32 = 0x02A3;
const T_FRAME: usize = 1;
const T_TICK: usize = 2;
const T_CORNER: usize = 3;

const M_LAST: usize = 1;
const M_PAUSE: usize = 2;
const M_AUTO: usize = 3;
const M_SITE: usize = 4;
const M_QUIT: usize = 5;
const M_FLAP: usize = 6;
const M_PIXEL: usize = 7;
const M_RESET: usize = 8;
const M_UPDATE: usize = 9;
const M_MUTE: usize = 10;
/// Дальше - громкость в процентах.
const M_VOLUME: usize = 500;
const VOLUME: u32 = 35;
/// Дальше - размер в процентах.
const M_SIZE: usize = 1000;

const ZOOM: std::ops::RangeInclusive<f32> = 0.7..=3.0;
const UPDATE_FIRST_MS: u64 = 60_000;
const UPDATE_EVERY_MS: u64 = 24 * 3_600_000;
const GLIDE_MS: u64 = 220;
/// Толщина полосы у края, где ждём мышь: на рабочем столе и поверх чужих окон.
const EDGE_DESKTOP: f32 = 90.0;
const EDGE_WINDOWS: f32 = 6.0;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APP_KEY: PCWSTR = w!("Software\\Florentin Planes");
const APP: PCWSTR = w!("Florentin Planes");
/// Класс окна; по нему программу находит установщик.
const CLASS: PCWSTR = w!("FlorentinPlanes");
/// Имя до версии 0.4: переносим настройки и убираем старый автозапуск.
const OLD: PCWSTR = w!("AirPlaneTracker");
const OLD_KEY: PCWSTR = w!("Software\\AirPlaneTracker");

/// Событие, которым UI будит сетевой поток, и флаг «принеси последний самолёт».
static WAKE: AtomicIsize = AtomicIsize::new(0);
static WANT_LAST: AtomicBool = AtomicBool::new(false);
static WANT_UPDATE: AtomicBool = AtomicBool::new(false);
static WANT_LOGO: Mutex<Option<String>> = Mutex::new(None);

enum Data {
    Live(Vec<Flight>),
    Last(Option<Flight>),
    Logo(String, Option<Vec<u8>>),
    /// Результат проверки обновлений и просил ли её человек.
    Update(Option<Option<Version>>, bool),
}

struct Surface { dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *mut u32, w: i32, h: i32 }

struct App {
    view: View,
    surface: Option<Surface>,
    pos: f32,
    tracking: bool,
    taskbar_created: u32,
    zoom: f32,
    dock: Dock,
    /// Любая точка на мониторе, где живёт табло.
    anchor: POINT,
    press: Press,
    /// Где окно сейчас, если его тащат.
    free: Option<(i32, i32)>,
    /// Откуда и с какого момента доезжает до края после броска.
    glide: Option<(i32, i32, u64)>,
    /// Вышедшая новая версия.
    update: Option<Version>,
    /// О ней ещё не сказали.
    announce: bool,
    /// Звучащий файл: Windows читает его прямо из этой памяти, пока играет.
    wav: Vec<u8>,
}

#[derive(Clone, Copy)]
enum Press {
    None,
    /// Кнопку нажали; пока мышь не сдвинулась, это клик.
    Down { mouse: POINT, win: (i32, i32) },
    Drag { mouse: POINT, win: (i32, i32) },
    /// Тянут за уголок: неподвижный угол, исходное расстояние до него и масштаб.
    Size { pin: (i32, i32), dist: f32, zoom: f32 },
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn now() -> u64 { unsafe { GetTickCount64() } }

/// Окно и его состояние живут в одном потоке; ссылку не держим через вызовы, крутящие сообщения.
#[allow(clippy::mut_from_ref)]
unsafe fn app<'a>(hwnd: HWND) -> Option<&'a mut App> {
    (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App).as_mut()
}

pub fn run() {
    unsafe {
        CreateMutexW(null(), 0, w!("Local\\FlorentinPlanes"));
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }

        migrate();
        let inst = GetModuleHandleW(null());
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = inst;
        wc.lpszClassName = CLASS;
        wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            CLASS, APP, WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), inst, null(),
        );
        if hwnd.is_null() { return; }
        let theme = if reg_get(w!("Pixel")) == Some(1) { Theme::Pixel } else { Theme::Flap };
        let state = Box::new(App {
            view: View::new(theme), surface: None, pos: 0.0, tracking: false,
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            zoom: (reg_get(w!("Zoom")).unwrap_or(100) as f32 / 100.0).clamp(*ZOOM.start(), *ZOOM.end()),
            dock: Dock::from_code(reg_get(w!("Edge")).unwrap_or(0), reg_get(w!("Along")).unwrap_or(0) as i32),
            anchor: POINT { x: reg_get(w!("ScreenX")).unwrap_or(1) as i32, y: reg_get(w!("ScreenY")).unwrap_or(1) as i32 },
            press: Press::None, free: None, glide: None, update: None, announce: false, wav: vec![],
        });
        let mut state = state;
        state.view.volume = Some(reg_get(w!("Volume")).unwrap_or(VOLUME).min(100) as f32 / 100.0);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        tray(hwnd, NIM_ADD);
        let first_run = reg_get(w!("Autostart")).is_none();
        if first_run { reg_set(w!("Autostart"), 1); }
        // Путь обновляем при каждом старте: exe могли перенести.
        if autostart() { set_autostart(true); }
        // Первый запуск: показываем, что программа жива
        if first_run { show(hwnd, WAITING); }
        SetCoalescableTimer(hwnd, T_CORNER, CORNER_MS, None, 60);

        WAKE.store(CreateEventW(null(), 0, 0, null()) as isize, SeqCst);
        let h = hwnd as isize;
        let _ = std::thread::Builder::new().stack_size(256 * 1024).spawn(move || network(h));

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 { DispatchMessageW(&msg); }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(s) = app(hwnd) else { return DefWindowProcW(hwnd, msg, wp, lp) };
    match msg {
        WM_DATA => {
            match *Box::from_raw(lp as *mut Data) {
                Data::Live(flights) => {
                    let quiet = quiet();
                    let a = s.view.deck.poll(flights, now(), quiet);
                    act(hwnd, a);
                    // О новой версии говорим один раз и только когда табло свободно
                    if s.announce && !quiet && !s.view.deck.paused && s.view.deck.card.is_none() {
                        s.announce = false;
                        if let Some(v) = s.update { reg_set(w!("ToldUpdate"), pack(v)); }
                        show(hwnd, UPDATE);
                    }
                }
                Data::Last(f) => show(hwnd, f.map_or(NO_DATA, |f| Card::Flight { f, past: true })),
                Data::Update(found, asked) => {
                    if let Some(v) = found { s.update = v; }
                    match (found, asked) {
                        (Some(Some(_)), true) => show(hwnd, UPDATE),
                        (Some(None), true) => show(hwnd, UP_TO_DATE),
                        (None, true) => show(hwnd, NO_DATA),
                        (Some(Some(v)), false) => s.announce = reg_get(w!("ToldUpdate")) != Some(pack(v)),
                        _ => {}
                    }
                }
                Data::Logo(code, png) => { s.view.set_logo(&code, png); pump(hwnd); }
            }
            0
        }
        WM_TIMER => {
            match wp {
                T_FRAME => frame(hwnd),
                T_TICK => { let a = s.view.deck.tick(now()); act(hwnd, a); }
                T_CORNER => {
                    let mut p: POINT = zeroed();
                    let ok = GetCursorPos(&mut p) != 0;
                    let under = WindowFromPoint(p);
                    let root = GetAncestor(under, GA_ROOT);
                    let root = if root.is_null() { under } else { root }; // у самого рабочего стола предка нет
                    let thick = if root == hwnd || desktop(root) { EDGE_DESKTOP } else { EDGE_WINDOWS } * dpi_scale(hwnd);
                    // Пока спрятано, размер картинки неизвестен - берём нераскрытую
                    let (w, h) = board_size(hwnd, s);
                    let inside = ok && s.dock.zone(area(s.anchor), w, h, thick as i32).has(p.x, p.y);
                    let a = s.view.deck.corner(inside && !(s.view.deck.card.is_none() && quiet()), now());
                    act(hwnd, a);
                }
                _ => {}
            }
            0
        }
        WM_MOUSEMOVE => {
            if !s.tracking {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                s.tracking = TrackMouseEvent(&mut t) != 0;
                s.view.hover(true, now());
                pump(hwnd);
            }
            moved(hwnd, s);
            0
        }
        WM_MOUSELEAVE_ => {
            s.tracking = false;
            if matches!(s.press, Press::None) { s.view.hover(false, now()); pump(hwnd); }
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            let (mut mouse, mut r): (POINT, RECT) = (zeroed(), zeroed());
            GetCursorPos(&mut mouse);
            GetWindowRect(hwnd, &mut r);
            let (x, y) = client(hwnd, s, lp);
            // Пока выезжает, картинка обрезана и координаты не те
            if s.view.visible() && s.pos >= 1.0 && s.glide.is_none() {
                s.press = if s.view.on_grip(x, y) {
                    let (right, bottom) = s.dock.grip();
                    let pin = (if right { r.left } else { r.right }, if bottom { r.top } else { r.bottom });
                    Press::Size { pin, dist: distance(mouse, pin), zoom: s.zoom }
                } else {
                    Press::Down { mouse, win: (r.left, r.top) }
                };
                SetCapture(hwnd);
            }
            0
        }
        WM_LBUTTONUP => {
            let was = std::mem::replace(&mut s.press, Press::None);
            ReleaseCapture();
            match was {
                Press::Down { .. } => {
                    let (x, y) = client(hwnd, s, lp);
                    match s.view.click(x, y, now()) {
                        Click::Act(_) => pump(hwnd),
                        Click::Open(url) => open(&url),
                        Click::Last => command(hwnd, M_LAST),
                        Click::Update => command(hwnd, M_UPDATE),
                        Click::Sound => command(hwnd, M_MUTE),
                        Click::None => {}
                    }
                }
                Press::Drag { .. } | Press::Size { .. } => dropped(hwnd, s),
                Press::None => {}
            }
            0
        }
        // Захват отобрали (Alt+Tab, системное окно): считаем, что отпустили
        WM_CAPTURECHANGED => {
            if !matches!(std::mem::replace(&mut s.press, Press::None), Press::None | Press::Down { .. }) { dropped(hwnd, s); }
            0
        }
        WM_MOUSEWHEEL => {
            let notches = (wp >> 16) as i16 as f32 / 120.0;
            set_zoom(hwnd, s, s.zoom * 1.08f32.powf(notches));
            save(s);
            0
        }
        WM_SETCURSOR => {
            let mut p: POINT = zeroed();
            GetCursorPos(&mut p);
            ScreenToClient(hwnd, &mut p);
            let k = scale(hwnd, s);
            let (r, b) = s.dock.grip();
            let c = if !s.view.on_grip(p.x as f32 / k, p.y as f32 / k) { IDC_HAND } else if r == b { IDC_SIZENWSE } else { IDC_SIZENESW };
            SetCursor(LoadCursorW(null_mut(), c));
            1
        }
        WM_TRAY => {
            let ev = (lp & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP { let a = s.view.deck.current(now()); act(hwnd, a) } else if ev == WM_RBUTTONUP { menu(hwnd) }
            0
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            if s.view.visible() { act(hwnd, Act::Redraw); }
            0
        }
        WM_DESTROY => { play(s, None); tray(hwnd, NIM_DELETE); PostQuitMessage(0); 0 }
        _ if msg == s.taskbar_created => { tray(hwnd, NIM_ADD); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ---------------------------------------------------------------- показ

unsafe fn act(hwnd: HWND, a: Act) {
    if a == Act::None { return; }
    if let Some(s) = app(hwnd) { s.view.apply(a, now()); }
    pump(hwnd);
}

unsafe fn show(hwnd: HWND, card: Card) {
    let Some(s) = app(hwnd) else { return };
    let a = s.view.deck.show(card, now());
    act(hwnd, a);
}

/// Завести кадры, если есть что рисовать, и попросить недостающий логотип.
unsafe fn pump(hwnd: HWND) {
    let Some(s) = app(hwnd) else { return };
    if let Some(code) = s.view.wants_logo() {
        if let Ok(mut w) = WANT_LOGO.lock() { *w = Some(code); }
        SetEvent(WAKE.load(SeqCst) as HANDLE);
    }
    if s.view.visible() || s.view.animating(now()) {
        SetTimer(hwnd, T_FRAME, FRAME_MS, None);
        SetTimer(hwnd, T_TICK, 250, None);
    }
}

unsafe fn frame(hwnd: HWND) {
    let Some(s) = app(hwnd) else { return };
    let t = now();
    s.view.grip = Some(s.dock.grip());
    if s.glide.is_some_and(|g| t >= g.2 + GLIDE_MS) { s.glide = None; }
    match s.view.step(t, scale(hwnd, s)) {
        Step::Hidden => {
            KillTimer(hwnd, T_FRAME);
            KillTimer(hwnd, T_TICK);
            (s.surface, s.tracking, s.glide) = (None, false, None);
            play(s, None);
            ShowWindow(hwnd, SW_HIDE);
        }
        Step::Draw { pos } => {
            s.pos = pos;
            if let Some(snd) = s.view.sound.take() { play(s, Some(snd)); }
            upload(s);
            present(hwnd, s);
            if !s.view.animating(t) && s.glide.is_none() { KillTimer(hwnd, T_FRAME); }
        }
    }
}

unsafe fn dpi_scale(hwnd: HWND) -> f32 { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 }
/// Пикселей экрана в одной точке табло.
unsafe fn scale(hwnd: HWND, s: &App) -> f32 { dpi_scale(hwnd) * s.zoom }

/// Рабочая область монитора, на котором точка; если его отключили - ближайшего.
unsafe fn area(p: POINT) -> Area {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
    Area { l: mi.rcWork.left, t: mi.rcWork.top, r: mi.rcWork.right, b: mi.rcWork.bottom }
}

/// Размер табло вместе с полями, в пикселях.
unsafe fn board_size(hwnd: HWND, s: &App) -> (i32, i32) {
    let k = scale(hwnd, s);
    let h = if s.surface.is_some() { s.view.height } else { 130.0 };
    (((W + MARGIN * 2.0) * k).ceil() as i32, ((h + MARGIN * 2.0) * k).ceil() as i32)
}

unsafe fn present(hwnd: HWND, s: &App) {
    let Some(f) = &s.surface else { return };
    let (w, h) = (f.w, board_size(hwnd, s).1.min(f.h));
    let area = area(s.anchor);
    let c = if let Some((x, y)) = s.free {
        Slice { x, y, sx: 0, sy: 0, w, h }
    } else if let Some((x0, y0, at)) = s.glide {
        let (x, y) = s.dock.place(area, w, h);
        let q = 1.0 - (now().saturating_sub(at) as f32 / GLIDE_MS as f32).min(1.0);
        let go = |a: i32, b: i32| b + ((a - b) as f32 * q * q * q) as i32;
        Slice { x: go(x0, x), y: go(y0, y), sx: 0, sy: 0, w, h }
    } else {
        s.dock.slide(area, w, h, s.pos)
    };
    let (dst, src, size) = (POINT { x: c.x, y: c.y }, POINT { x: c.sx, y: c.sy }, SIZE { cx: c.w, cy: c.h });
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    UpdateLayeredWindow(hwnd, null_mut(), &dst, &size, f.dc, &src, 0, &blend, ULW_ALPHA);
    if IsWindowVisible(hwnd) == 0 {
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

/// Проиграть звук, оборвав прежний; None - тишина.
unsafe fn play(s: &mut App, snd: Option<(Vec<i16>, u32)>) {
    if !s.wav.is_empty() { PlaySoundW(null(), null_mut(), 0); }
    s.wav = snd.map(|(pcm, rate)| sound::wav(&pcm, rate)).unwrap_or_default();
    if !s.wav.is_empty() { PlaySoundW(s.wav.as_ptr() as PCWSTR, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT); }
}

unsafe fn set_volume(hwnd: HWND, percent: u32) {
    let Some(s) = app(hwnd) else { return };
    if percent > 0 { reg_set(w!("LastVolume"), percent); }
    reg_set(w!("Volume"), percent);
    s.view.volume = Some(percent as f32 / 100.0);
    play(s, None);
    s.view.try_sound();
    if let Some(snd) = s.view.sound.take() { play(s, Some(snd)); }
    pump(hwnd);
}

// ---------------------------------------------------------------- место и размер

/// Координаты мыши из сообщения - в точках картинки.
unsafe fn client(hwnd: HWND, s: &App, lp: LPARAM) -> (f32, f32) {
    let k = scale(hwnd, s);
    ((lp & 0xFFFF) as i16 as f32 / k, ((lp >> 16) & 0xFFFF) as i16 as f32 / k)
}

fn distance(p: POINT, pin: (i32, i32)) -> f32 { ((p.x - pin.0) as f32).hypot((p.y - pin.1) as f32).max(1.0) }

unsafe fn moved(hwnd: HWND, s: &mut App) {
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    if let Press::Down { mouse, win } = s.press {
        let far = 5.0 * dpi_scale(hwnd);
        if distance(p, (mouse.x, mouse.y)) < far { return; }
        s.press = Press::Drag { mouse, win };
        SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL));
    }
    match s.press {
        Press::Drag { mouse, win } => {
            s.free = Some((win.0 + p.x - mouse.x, win.1 + p.y - mouse.y));
            s.anchor = p; // табло переезжает на тот монитор, где мышь
            present(hwnd, s);
        }
        Press::Size { pin, dist, zoom } => {
            set_zoom(hwnd, s, zoom * distance(p, pin) / dist);
            // У нижнего края неподвижен правый угол: левый край едет следом
            if s.dock.edge == Edge::Bottom { s.dock.along = (pin.0 - board_size(hwnd, s).0 - area(s.anchor).l).max(0); }
        }
        _ => {}
    }
}

unsafe fn dropped(hwnd: HWND, s: &mut App) {
    if let Some((x, y)) = s.free.take() {
        let (w, h) = board_size(hwnd, s);
        s.dock = Dock::drop(area(s.anchor), x, y, w, h);
        s.glide = Some((x, y, now()));
    }
    save(s);
    // Табло могло уехать из-под мыши; если нет, следующее же движение вернёт наведение
    s.tracking = false;
    s.view.hover(false, now());
    pump(hwnd);
}

/// Не меньше читаемого и не больше экрана, даже раскрытым.
unsafe fn set_zoom(hwnd: HWND, s: &mut App, z: f32) {
    let (a, d, m) = (area(s.anchor), dpi_scale(hwnd), MARGIN * 2.0);
    let fit = ((a.r - a.l) as f32 / (W + m)).min((a.b - a.t) as f32 / (s.view.full_height() + m)) / d;
    let z = z.min(fit).clamp(*ZOOM.start(), *ZOOM.end());
    if (z - s.zoom).abs() < 0.001 { return; }
    s.zoom = z;
    s.view.touch();
    pump(hwnd);
}

unsafe fn save(s: &App) {
    reg_set(w!("Zoom"), (s.zoom * 100.0).round() as u32);
    reg_set(w!("Edge"), s.dock.code());
    reg_set(w!("Along"), s.dock.along as u32);
    reg_set(w!("ScreenX"), s.anchor.x as u32);
    reg_set(w!("ScreenY"), s.anchor.y as u32);
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { SelectObject(self.dc, self.old); DeleteObject(self.bmp); DeleteDC(self.dc); }
    }
}

unsafe fn upload(s: &mut App) {
    let c = &s.view.canvas;
    let (w, h) = (c.w as i32, c.h as i32);
    if !s.surface.as_ref().is_some_and(|f| (f.w, f.h) == (w, h)) {
        s.surface = None;
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32,
            biCompression: BI_RGB, ..zeroed()
        };
        let mut bits: *mut c_void = null_mut();
        let dc = CreateCompatibleDC(null_mut());
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() { DeleteDC(dc); return; }
        let old = SelectObject(dc, bmp);
        s.surface = Some(Surface { dc, bmp, old, bits: bits as *mut u32, w, h });
    }
    if let Some(f) = &s.surface { std::ptr::copy_nonoverlapping(c.px.as_ptr(), f.bits, c.px.len()); }
}

/// Полноэкранная игра, видео или презентация - не лезем.
unsafe fn quiet() -> bool {
    let mut st = 0;
    if SHQueryUserNotificationState(&mut st) != 0 { return false; }
    match st {
        QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE => true,
        // «Занято» бывает и ложным (живые обои, оверлеи): проверяем, что на экран развёрнуто активное окно
        QUNS_BUSY => {
            let w = GetForegroundWindow();
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            let mut r: RECT = zeroed();
            !w.is_null() && !desktop(w)
                && GetWindowRect(w, &mut r) != 0
                && GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTOPRIMARY), &mut mi) != 0
                && r.left <= mi.rcMonitor.left && r.top <= mi.rcMonitor.top
                && r.right >= mi.rcMonitor.right && r.bottom >= mi.rcMonitor.bottom
        }
        _ => false,
    }
}

/// Рабочий стол (в том числе с живыми обоями)?
unsafe fn desktop(w: HWND) -> bool {
    let mut b = [0u16; 32];
    let n = GetClassNameW(w, b.as_mut_ptr(), b.len() as i32).max(0) as usize;
    w == GetDesktopWindow() || matches!(String::from_utf16_lossy(&b[..n]).as_str(), "Progman" | "WorkerW")
}

// ---------------------------------------------------------------- трей

unsafe fn tray(hwnd: HWND, op: u32) {
    let mut n: NOTIFYICONDATAW = zeroed();
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    n.uCallbackMessage = WM_TRAY;
    let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
    n.hIcon = LoadImageW(GetModuleHandleW(null()), 1 as PCWSTR, IMAGE_ICON, cx, cy, LR_SHARED) as HICON;
    for (d, c) in n.szTip.iter_mut().zip("Florentin Planes".encode_utf16()) { *d = c; }
    Shell_NotifyIconW(op, &n);
}

unsafe fn menu(hwnd: HWND) {
    let Some((paused, theme, zoom, update, volume)) = app(hwnd).map(|s| (s.view.deck.paused, s.view.theme, s.zoom, s.update, s.view.volume)) else { return };
    let m = CreatePopupMenu();
    let check = |on: bool| if on { MF_CHECKED } else { 0 };
    AppendMenuW(m, 0, M_LAST, w!("Last plane"));
    AppendMenuW(m, 0, M_SITE, w!("Open live board"));
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, check(theme == Theme::Flap), M_FLAP, w!("Style: split-flap"));
    AppendMenuW(m, check(theme == Theme::Pixel), M_PIXEL, w!("Style: pixel retro"));
    let sizes = CreatePopupMenu();
    for p in [75usize, 100, 125, 150, 200] {
        AppendMenuW(sizes, check((zoom * 100.0).round() as usize == p), M_SIZE + p, wide(&format!("{p}%")).as_ptr());
    }
    AppendMenuW(m, MF_POPUP, sizes as usize, w!("Size"));
    let sounds = CreatePopupMenu();
    for (p, name) in [(0usize, w!("Off")), (15, w!("Quiet")), (35, w!("Medium")), (100, w!("Loud"))] {
        AppendMenuW(sounds, check((volume.unwrap_or(0.0) * 100.0).round() as usize == p), M_VOLUME + p, name);
    }
    AppendMenuW(m, MF_POPUP, sounds as usize, w!("Sound"));
    AppendMenuW(m, 0, M_RESET, w!("Reset size and position"));
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, check(paused), M_PAUSE, w!("Pause notifications"));
    AppendMenuW(m, check(autostart()), M_AUTO, w!("Start with Windows"));
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    let label = match update {
        Some(v) => format!("Get version {}.{}.{}...", v.0, v.1, v.2),
        None => format!("Check for updates ({})", env!("CARGO_PKG_VERSION")),
    };
    AppendMenuW(m, 0, M_UPDATE, wide(&label).as_ptr());
    AppendMenuW(m, 0, M_QUIT, w!("Quit"));
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    SetForegroundWindow(hwnd); // иначе меню не закроется кликом мимо
    let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, hwnd, null());
    DestroyMenu(m);
    command(hwnd, id as usize);
}

unsafe fn command(hwnd: HWND, id: usize) {
    match id {
        M_LAST => {
            WANT_LAST.store(true, SeqCst);
            SetEvent(WAKE.load(SeqCst) as HANDLE);
        }
        M_SITE => open(SITE),
        M_PAUSE => if let Some(s) = app(hwnd) { s.view.deck.pause(!s.view.deck.paused) },
        M_FLAP | M_PIXEL => {
            reg_set(w!("Pixel"), (id == M_PIXEL) as u32);
            if let Some(s) = app(hwnd) { s.view.set_theme(if id == M_PIXEL { Theme::Pixel } else { Theme::Flap }, now()); }
            pump(hwnd);
        }
        M_AUTO => {
            let on = !autostart();
            reg_set(w!("Autostart"), on as u32);
            set_autostart(on);
        }
        // Скачивание - в браузере, руками человека: сама программа ничего не ставит
        M_UPDATE => match app(hwnd).and_then(|s| s.update) {
            Some(v) => open(&updates::page(v)),
            None => {
                WANT_UPDATE.store(true, SeqCst);
                SetEvent(WAKE.load(SeqCst) as HANDLE);
            }
        },
        M_RESET => {
            let Some(s) = app(hwnd) else { return };
            (s.dock, s.anchor) = (Dock::HOME, POINT { x: 1, y: 1 });
            resize_to(hwnd, s, 1.0);
        }
        M_MUTE => {
            let on = reg_get(w!("Volume")).unwrap_or(VOLUME) > 0;
            set_volume(hwnd, if on { 0 } else { reg_get(w!("LastVolume")).unwrap_or(VOLUME) });
        }
        M_VOLUME..=600 => set_volume(hwnd, (id - M_VOLUME) as u32),
        M_SIZE.. => if let Some(s) = app(hwnd) { resize_to(hwnd, s, (id - M_SIZE) as f32 / 100.0) },
        M_QUIT => { DestroyWindow(hwnd); }
        _ => {}
    }
}

/// Размер из меню: применить, запомнить и сразу показать, что получилось.
unsafe fn resize_to(hwnd: HWND, s: &mut App, z: f32) {
    set_zoom(hwnd, s, z);
    save(s);
    let a = if s.view.visible() { Act::Redraw } else { s.view.deck.current(now()) };
    act(hwnd, a);
}

unsafe fn open(url: &str) {
    ShellExecuteW(null_mut(), w!("open"), wide(url).as_ptr(), null(), null(), SW_SHOWNORMAL);
}

// ---------------------------------------------------------------- автозапуск

unsafe fn reg_get(name: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    (RegGetValueW(HKEY_CURRENT_USER, APP_KEY, name, RRF_RT_REG_DWORD, null_mut(), &mut v as *mut _ as _, &mut n) == 0).then_some(v)
}
unsafe fn reg_set(name: PCWSTR, v: u32) {
    RegSetKeyValueW(HKEY_CURRENT_USER, APP_KEY, name, REG_DWORD, &v as *const _ as _, 4);
}
unsafe fn autostart() -> bool { reg_get(w!("Autostart")) == Some(1) }

unsafe fn set_autostart(on: bool) {
    if !on { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, APP); return; }
    let Some(exe) = std::env::current_exe().ok() else { return };
    let v = wide(&format!("\"{}\"", exe.display()));
    RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, APP, REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32);
}

fn pack(v: Version) -> u32 { v.0 << 20 | (v.1 & 0x3FF) << 10 | v.2 & 0x3FF }

/// Переезд с AirPlaneTracker: закрыть старую копию, забрать её настройки и логотипы, убрать её автозапуск.
unsafe fn migrate() {
    let old = FindWindowW(OLD, OLD);
    if !old.is_null() { PostMessageW(old, WM_CLOSE, 0, 0); }
    let mut key: HKEY = null_mut();
    if RegOpenKeyExW(HKEY_CURRENT_USER, OLD_KEY, 0, KEY_READ, &mut key) != 0 { return; }
    let get = |name: PCWSTR| {
        let (mut v, mut n) = (0u32, 4u32);
        (RegGetValueW(key, null(), name, RRF_RT_REG_DWORD, null_mut(), &mut v as *mut _ as _, &mut n) == 0).then_some(v)
    };
    for name in [w!("Autostart"), w!("Pixel"), w!("Zoom"), w!("Edge"), w!("Along"), w!("ScreenX"), w!("ScreenY")] {
        if let (Some(v), None) = (get(name), reg_get(name)) { reg_set(name, v); }
    }
    RegCloseKey(key);
    RegDeleteKeyW(HKEY_CURRENT_USER, OLD_KEY);
    RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, OLD);
    if let Some(d) = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from) {
        let _ = std::fs::rename(d.join("AirPlaneTracker"), d.join("Florentin Planes"));
    }
}

// ---------------------------------------------------------------- сеть

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) { unsafe { if !self.0.is_null() { WinHttpCloseHandle(self.0); } } }
}

fn network(hwnd: isize) {
    let base = api_base();
    unsafe {
        let ses = Handle(WinHttpOpen(w!("FlorentinPlanes/0.4"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        WinHttpSetTimeouts(ses.0, 10_000, 10_000, 10_000, 10_000);
        let send = |d: Data| {
            let p = Box::into_raw(Box::new(d));
            if PostMessageW(hwnd as HWND, WM_DATA, 0, p as LPARAM) == 0 { drop(Box::from_raw(p)); }
        };
        let (mut next, mut first) = (0u64, true);
        // Обновления: через минуту после старта, потом раз в сутки
        let mut next_update = now() + UPDATE_FIRST_MS;
        loop {
            // Будят и ради логотипа или последнего рейса - обычный опрос при этом не учащаем
            let logo = WANT_LOGO.lock().ok().and_then(|mut w| w.take());
            if let Some(code) = logo {
                let png = logo::urls(&code).iter().find_map(|u| get(&ses, u));
                send(Data::Logo(code, png));
            }
            if WANT_LAST.swap(false, SeqCst) {
                let f = get(&ses, &format!("{base}/flights/history")).and_then(|b| parse(&b));
                send(Data::Last(f.and_then(|v| v.into_iter().next())));
            }
            let asked = WANT_UPDATE.swap(false, SeqCst);
            if asked || now() >= next_update {
                next_update = now() + UPDATE_EVERY_MS;
                let found = get(&ses, &updates::url()).and_then(|b| updates::newer(&b, updates::current()));
                send(Data::Update(found, asked));
            }
            if first || now() >= next {
                first = false;
                let live = get(&ses, &format!("{base}/flights")).and_then(|b| parse(&b));
                next = now() + if live.is_some() { POLL_MS } else { POLL_ERROR_MS } as u64;
                if let Some(v) = live { send(Data::Live(v)); }
            }
            WaitForSingleObject(WAKE.load(SeqCst) as HANDLE, next.saturating_sub(now()) as u32);
        }
    }
}

unsafe fn get(ses: &Handle, url: &str) -> Option<Vec<u8>> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, url.strip_prefix("http://")?),
    };
    let (host, path) = rest.split_once('/')?;
    let (host, port) = match host.split_once(':') {
        Some((h, p)) => (h, p.parse().ok()?),
        None => (host, if secure { 443 } else { 80 }),
    };
    let con = Handle(WinHttpConnect(ses.0, wide(host).as_ptr(), port, 0));
    let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
    let req = Handle(WinHttpOpenRequest(con.0, w!("GET"), wide(&format!("/{path}")).as_ptr(), null(), null(), null(), flags));
    if req.0.is_null()
        || WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
        || WinHttpReceiveResponse(req.0, null_mut()) == 0
    { return None; }
    let (mut code, mut n) = (0u32, 4u32);
    WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut code as *mut _ as _, &mut n, null_mut());
    if code != 200 { return None; }
    let (mut body, mut buf) = (Vec::new(), [0u8; 8192]);
    loop {
        let mut got = 0u32;
        if WinHttpReadData(req.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut got) == 0 { return None; }
        if got == 0 { return Some(body); }
        body.extend_from_slice(&buf[..got as usize]);
        if body.len() > 2_000_000 { return None; }
    }
}
