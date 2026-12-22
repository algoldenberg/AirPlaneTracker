//! macOS: чистый AppKit - панель без рамки, значок в строке меню, NSURLSession. Без webview.
//! Всё живёт в главном потоке, поэтому состояние - в thread_local.

use crate::{core::*, dock::*, logo, sound, view::*};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::time::Instant;

const BUNDLE_ID: &str = "online.roshpinaoverhead.desktop";
/// Ключ, с которым нас запускает автозапуск.
const LOGIN: &str = "--login";
const MOVE_ME: Card = Card::Words("MOVE ME TO", "APPLICATIONS");
const T_PAUSE: isize = 2;
const T_AUTO: isize = 3;
const T_FLAP: isize = 4;
const T_PIXEL: isize = 5;
const T_UPDATE: isize = 6;
/// Дальше - громкость и размер в процентах.
const T_VOLUME: isize = 500;
const T_SIZE: isize = 1000;

const VOLUME: isize = 35;
const ZOOM: std::ops::RangeInclusive<f32> = 0.7..=3.0;
const GLIDE_MS: u64 = 220;
/// Толщина полосы у края, где ждём мышь.
const EDGE: i32 = 8;
const UPDATE_FIRST_S: f64 = 60.0;
const UPDATE_EVERY_MS: u64 = 24 * 3_600_000;

struct App {
    view: View,
    start: Instant,
    pos: f32,
    panel: Retained<NSPanel>,
    card: Retained<CardView>,
    delegate: Retained<Delegate>,
    session: Retained<NSURLSession>,
    base: String,
    frames: Option<Retained<NSTimer>>,
    tick: Option<Retained<NSTimer>>,
    retry_at: u64,
    busy: bool,
    zoom: f32,
    dock: Dock,
    /// Любая точка на мониторе, где живёт табло (координаты сверху вниз).
    anchor: (i32, i32),
    press: Press,
    /// Где табло сейчас, если его тащат.
    free: Option<(i32, i32)>,
    /// Откуда и с какого момента доезжает до края после броска.
    glide: Option<(i32, i32, u64)>,
    update: Option<Version>,
    announce: bool,
    next_update: u64,
    sound: Option<Retained<NSSound>>,
    _status: Retained<NSStatusItem>,
    _activity: Retained<ProtocolObject<dyn NSObjectProtocol>>,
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

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

/// Короткое заимствование; внутри нельзя звать то, что само придёт в `with`.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

impl App {
    fn now(&self) -> u64 { self.start.elapsed().as_millis() as u64 }
    /// Размер табло вместе с полями, в точках экрана.
    fn size(&self) -> (i32, i32) {
        let h = if self.view.canvas.w > 0 { self.view.height } else { 130.0 };
        (((W + MARGIN * 2.0) * self.zoom).ceil() as i32, ((h + MARGIN * 2.0) * self.zoom).ceil() as i32)
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> NSRect {
    NSRect::new(NSPoint::new(x as f64, y as f64), NSSize::new(w as f64, h as f64))
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "APTCardView"]
    struct CardView;

    impl CardView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool { true }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _e: Option<&NSEvent>) -> bool { true }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _r: NSRect) {
            if let Some(Some(rep)) = with(|a| bitmap(&a.view.canvas)) {
                // Координаты вида идут сверху вниз; без respectFlipped картинка ложится вверх ногами
                unsafe {
                    rep.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                        self.bounds(), NSRect::ZERO, NSCompositingOperation::SourceOver, 1.0, true, None);
                }
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, e: &NSEvent) { pressed(self.spot(e), self.mtm()); }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _e: &NSEvent) { moved(self.mtm()); }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, e: &NSEvent) { released(self.spot(e), self.mtm()); }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, e: &NSEvent) {
            // У трекпада дельты мелкие и частые, у колеса - по одной на щелчок
            let d = e.scrollingDeltaY() as f32 * if e.hasPreciseScrollingDeltas() { 0.004 } else { 0.08 };
            if let Some(z) = with(|a| a.zoom * (1.0 + d.clamp(-0.2, 0.2))) { set_zoom(z, self.mtm()); save(); }
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _e: &NSEvent) { hover(true); }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _e: &NSEvent) {
            if with(|a| matches!(a.press, Press::None)).unwrap_or(false) { hover(false); }
        }
    }
);

impl CardView {
    /// Место события в точках табло.
    fn spot(&self, e: &NSEvent) -> (f32, f32) {
        let p = self.convertPoint_fromView(e.locationInWindow(), None);
        let k = with(|a| a.zoom).unwrap_or(1.0);
        (p.x as f32 / k, p.y as f32 / k)
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "APTDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    impl Delegate {
        #[unsafe(method(poll:))]
        fn poll(&self, _t: Option<&AnyObject>) {
            let due = with(|a| !a.busy && a.now() >= a.retry_at).unwrap_or(false);
            if due { fetch(false); }
        }
        #[unsafe(method(tick:))]
        fn tick(&self, _t: Option<&AnyObject>) {
            if let Some(x) = with(|a| { let n = a.now(); a.view.deck.tick(n) }) { act(x); }
        }
        #[unsafe(method(frame:))]
        fn frame(&self, _t: Option<&AnyObject>) { frame(); }
        #[unsafe(method(corner:))]
        fn corner(&self, _t: Option<&AnyObject>) { corner(self.mtm()); }
        #[unsafe(method(styleFlap:))]
        fn style_flap(&self, _s: Option<&AnyObject>) { set_theme(Theme::Flap); }
        #[unsafe(method(stylePixel:))]
        fn style_pixel(&self, _s: Option<&AnyObject>) { set_theme(Theme::Pixel); }

        #[unsafe(method(showLast:))]
        fn show_last(&self, _s: Option<&AnyObject>) { fetch(true); }
        #[unsafe(method(openSite:))]
        fn open_site(&self, _s: Option<&AnyObject>) { open(SITE); }
        #[unsafe(method(togglePause:))]
        fn toggle_pause(&self, _s: Option<&AnyObject>) { with(|a| { let on = !a.view.deck.paused; a.view.deck.pause(on) }); }
        #[unsafe(method(toggleAutostart:))]
        fn toggle_autostart(&self, _s: Option<&AnyObject>) {
            // Не вышло - говорим почему, иначе галочка просто «не нажимается»
            if !set_autostart(!autostart()) { show(if installed().is_none() { MOVE_ME } else { Card::Words("LOGIN ITEM", "NOT ALLOWED") }); }
        }

        #[unsafe(method(setSize:))]
        fn set_size(&self, i: &NSMenuItem) { resize_to((i.tag() - T_SIZE) as f32 / 100.0, self.mtm()); }
        #[unsafe(method(setVolume:))]
        fn set_volume(&self, i: &NSMenuItem) { set_volume(i.tag() - T_VOLUME); }
        #[unsafe(method(reset:))]
        fn reset(&self, _s: Option<&AnyObject>) {
            with(|a| (a.dock, a.anchor) = (Dock::HOME, (1, 1)));
            resize_to(1.0, self.mtm());
        }
        #[unsafe(method(checkUpdate:))]
        fn check_update(&self, _s: Option<&AnyObject>) { update_or_check(); }
        #[unsafe(method(updateTimer:))]
        fn update_timer(&self, _t: Option<&AnyObject>) {
            if with(|a| a.now() >= a.next_update).unwrap_or(false) { fetch_update(false); }
        }

        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            let Some((paused, theme, zoom, volume, update)) = with(|a| (a.view.deck.paused, a.view.theme, a.zoom, a.view.volume, a.update)) else { return };
            let (zoom, volume) = ((zoom * 100.0).round() as isize, (volume.unwrap_or(0.0) * 100.0).round() as isize);
            for i in menu.itemArray().iter() {
                let on = match i.tag() {
                    T_PAUSE => paused,
                    T_AUTO => autostart(),
                    T_FLAP => theme == Theme::Flap,
                    T_PIXEL => theme == Theme::Pixel,
                    T_UPDATE => {
                        i.setTitle(&NSString::from_str(&match update {
                            Some(v) => format!("Get version {}.{}.{}...", v.0, v.1, v.2),
                            None => format!("Check for updates ({})", env!("CARGO_PKG_VERSION")),
                        }));
                        false
                    }
                    t if t >= T_SIZE => t - T_SIZE == zoom,
                    t if t >= T_VOLUME => t - T_VOLUME == volume,
                    _ => continue,
                };
                i.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
            }
        }
    }

    unsafe impl NSMenuDelegate for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        /// Программу открыли ещё раз, пока она работает.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopened(&self, _app: &NSApplication, _visible: bool) -> bool {
            if replaced() { restart(); } else { show(WAITING); }
            false
        }
    }
);

extern "C" { fn kill(pid: i32, signal: i32) -> i32; }

/// Работать должна одна копия. Открытая руками заменяет прежнюю: так новая версия вытесняет старую.
fn take_over(login: bool) -> bool {
    let me = std::process::id() as i32;
    let old: Vec<i32> = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(BUNDLE_ID))
        .iter().map(|a| -> i32 { unsafe { msg_send![&*a, processIdentifier] } }).filter(|&p| p > 0 && p != me).collect();
    if login { return old.is_empty(); }
    for signal in [15, 9] {
        for &p in &old { unsafe { kill(p, signal); } }
        for _ in 0..20 {
            if old.iter().all(|&p| unsafe { kill(p, 0) } != 0) { return true; }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    true
}

fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(PathBuf::from)
}

/// На диске уже лежит другая версия: .app заменили, а работаем ещё мы.
fn replaced() -> bool {
    let Some(plist) = bundle().and_then(|b| std::fs::read_to_string(b.join("Contents/Info.plist")).ok()) else { return false };
    !plist.contains(concat!("<string>", env!("CARGO_PKG_VERSION"), "</string>"))
}

/// Новая копия сама закроет эту, см. `take_over`.
fn restart() {
    if let Some(b) = bundle() { let _ = std::process::Command::new("/usr/bin/open").arg("-n").arg(b).spawn(); }
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("главный поток");
    let login = std::env::args().any(|a| a == LOGIN); // из автозапуска: молча и не мешая уже работающей
    if !take_over(login) { return; }

    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let delegate: Retained<Delegate> = unsafe { msg_send![super(Delegate::alloc(mtm).set_ivars(())), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let card: Retained<CardView> = unsafe { msg_send![super(CardView::alloc(mtm).set_ivars(())), initWithFrame: rect(0.0, 0.0, W, 100.0)] };
    let area = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(), rect(0.0, 0.0, 0.0, 0.0),
            NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect,
            Some(&card), None,
        )
    };
    card.addTrackingArea(&area);

    let base = api_base();
    let mut view = View::new(if support("pixel").exists() { Theme::Pixel } else { Theme::Flap });
    view.volume = Some(setting("Volume", VOLUME).clamp(0, 100) as f32 / 100.0);
    let status = status_item(mtm, &delegate);
    let state = App {
        view, start: Instant::now(), pos: 0.0,
        panel: panel(mtm, &card), card, delegate, session: session(), base,
        frames: None, tick: None, retry_at: 0, busy: false,
        zoom: (setting("Zoom", 100) as f32 / 100.0).clamp(*ZOOM.start(), *ZOOM.end()),
        dock: Dock::from_code(setting("Edge", 0) as u32, setting("Along", 0) as i32),
        anchor: (setting("ScreenX", 1) as i32, setting("ScreenY", 1) as i32),
        press: Press::None, free: None, glide: None, update: None, announce: false, next_update: 0, sound: None,
        _status: status,
        // Иначе App Nap растянет опрос на минуты: видимых окон у нас обычно нет. Сну Mac это не мешает.
        _activity: NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiatedAllowingIdleSystemSleep, &NSString::from_str("flight polling")),
    };
    let poll = timer(&state.delegate, sel!(poll:), POLL_MS as f64 / 1000.0);
    poll.setTolerance(1.0);
    timer(&state.delegate, sel!(corner:), CORNER_MS as f64 / 1000.0).setTolerance(0.06);
    timer(&state.delegate, sel!(updateTimer:), UPDATE_FIRST_S).setTolerance(10.0);
    APP.with(|a| *a.borrow_mut() = Some(state));

    // Пока .app не перенесли из загрузок, автозапуск не включить - подсказка появится и на следующем старте
    let temp = installed().is_none();
    if !support("ran").exists() {
        if !temp { touch("ran"); }
        set_autostart(true);
    } else if autostart() {
        set_autostart(true); // .app могли перенести - обновляем путь
    }
    // Запустили руками - покажемся, иначе кажется, что программа не открылась
    if !login { show(if temp { MOVE_ME } else { WAITING }); }
    fetch(false);
    app.run();
}

fn panel(mtm: MainThreadMarker, card: &CardView) -> Retained<NSPanel> {
    let p: Retained<NSPanel> = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm), rect(0.0, 0.0, W, 100.0),
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered, true,
    );
    p.setLevel(NSStatusWindowLevel);
    p.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle);
    p.setOpaque(false);
    p.setBackgroundColor(Some(&NSColor::clearColor()));
    p.setHasShadow(false);
    p.setHidesOnDeactivate(false);
    unsafe { p.setReleasedWhenClosed(false) };
    if let Some(v) = p.contentView() { v.addSubview(card); }
    p
}

fn status_item(mtm: MainThreadMarker, d: &Delegate) -> Retained<NSStatusItem> {
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    if let Some(b) = item.button(mtm) {
        match NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str("airplane"), Some(&NSString::from_str("Florentin Planes"))) {
            Some(i) => b.setImage(Some(&i)),
            None => b.setTitle(&NSString::from_str("✈\u{FE0E}")),
        }
    }
    let menu = NSMenu::new(mtm);
    let add = |title: &str, action, tag: isize| {
        let i = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), Some(action), &NSString::new())
        };
        i.setTag(tag);
        if action != sel!(terminate:) { unsafe { i.setTarget(Some(d)) }; }
        menu.addItem(&i);
    };
    add("Last plane", sel!(showLast:), 0);
    add("Open live board", sel!(openSite:), 0);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add("Style: split-flap", sel!(styleFlap:), T_FLAP);
    add("Style: pixel retro", sel!(stylePixel:), T_PIXEL);
    let sub = |title: &str, action, items: &[(&str, isize)]| {
        let m = NSMenu::new(mtm);
        for (name, tag) in items {
            let i = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(name), Some(action), &NSString::new())
            };
            i.setTag(*tag);
            unsafe { i.setTarget(Some(d)) };
            m.addItem(&i);
        }
        m.setDelegate(Some(ProtocolObject::from_ref(d)));
        let i = NSMenuItem::new(mtm);
        i.setTitle(&NSString::from_str(title));
        i.setSubmenu(Some(&m));
        menu.addItem(&i);
    };
    sub("Size", sel!(setSize:), &[("75%", T_SIZE + 75), ("100%", T_SIZE + 100), ("125%", T_SIZE + 125), ("150%", T_SIZE + 150), ("200%", T_SIZE + 200)]);
    sub("Sound", sel!(setVolume:), &[("Off", T_VOLUME), ("Quiet", T_VOLUME + 15), ("Medium", T_VOLUME + 35), ("Loud", T_VOLUME + 100)]);
    add("Reset size and position", sel!(reset:), 0);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add("Pause notifications", sel!(togglePause:), T_PAUSE);
    add("Start at login", sel!(toggleAutostart:), T_AUTO);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add("Check for updates", sel!(checkUpdate:), T_UPDATE);
    add("Quit", sel!(terminate:), 0);
    menu.setDelegate(Some(ProtocolObject::from_ref(d)));
    item.setMenu(Some(&menu));
    item
}

fn timer(d: &Delegate, s: objc2::runtime::Sel, every: f64) -> Retained<NSTimer> {
    let t = unsafe { NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(every, d, s, None, true) };
    unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&t, NSRunLoopCommonModes) };
    t
}

// ---------------------------------------------------------------- показ

fn act(x: Act) {
    if x == Act::None { return; }
    with(|a| { let n = a.now(); a.view.apply(x, n) });
    pump();
}

fn show(card: Card) {
    if let Some(x) = with(|a| { let n = a.now(); a.view.deck.show(card, n) }) { act(x); }
}

fn hover(on: bool) {
    with(|a| { let n = a.now(); a.view.hover(on, n) });
    pump();
}

fn set_theme(t: Theme) {
    if t == Theme::Pixel { touch("pixel"); } else { let _ = std::fs::remove_file(support("pixel")); }
    with(|a| { let n = a.now(); a.view.set_theme(t, n) });
    pump();
}

/// Мышь у края, за которым спряталось табло. Опрос пять раз в секунду дешевле, чем ловить каждое движение.
fn corner(mtm: MainThreadMarker) {
    let Some(anchor) = with(|a| a.anchor) else { return };
    let Some((_, v, full)) = screen_at(mtm, anchor) else { return };
    let (x, y) = mouse(mtm);
    let x = with(|a| {
        let (w, h) = a.size();
        let mut z = a.dock.zone(v, w, h, EDGE);
        // Мышь удобно бросать в самый край стекла, а рабочая область кончается у строки меню и Dock
        if z.l == v.l { z.l = full.l; }
        if z.t == v.t { z.t = full.t; }
        if z.r == v.r { z.r = full.r + 1; }
        if z.b == v.b && a.dock.edge != Edge::Bottom { z.b = full.b + 1; }
        let n = a.now();
        a.view.deck.corner(z.has(x, y), n)
    });
    if let Some(x) = x { act(x); }
}

// Координаты в macOS идут снизу вверх от основного экрана; геометрия табло считает сверху вниз.

fn top(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm).firstObject().map_or(0.0, |s| s.frame().origin.y + s.frame().size.height)
}

fn mouse(mtm: MainThreadMarker) -> (i32, i32) {
    let p = NSEvent::mouseLocation();
    (p.x.floor() as i32, (top(mtm) - p.y).floor() as i32)
}

/// Экран с точкой (или основной, если его отключили): сам экран, рабочая область и весь экран.
fn screen_at(mtm: MainThreadMarker, (x, y): (i32, i32)) -> Option<(Retained<NSScreen>, Area, Area)> {
    let t = top(mtm);
    let area = |r: NSRect| Area {
        l: r.origin.x as i32, t: (t - r.origin.y - r.size.height) as i32,
        r: (r.origin.x + r.size.width) as i32, b: (t - r.origin.y) as i32,
    };
    let all = NSScreen::screens(mtm);
    let s = all.iter().find(|s| area(s.frame()).has(x, y)).or_else(|| all.firstObject())?;
    let (v, f) = (area(s.visibleFrame()), area(s.frame()));
    Some((s, v, f))
}

// ---------------------------------------------------------------- место, размер, звук

fn distance(a: (i32, i32), b: (i32, i32)) -> f32 { ((a.0 - b.0) as f32).hypot((a.1 - b.1) as f32).max(1.0) }

fn pressed((x, y): (f32, f32), mtm: MainThreadMarker) {
    let m = mouse(mtm);
    with(|a| {
        // Пока выезжает, табло видно не целиком
        if !a.view.visible() || a.pos < 1.0 || a.glide.is_some() { return; }
        let Some((_, v, _)) = screen_at(mtm, a.anchor) else { return };
        let (w, h) = a.size();
        let win = a.dock.place(v, w, h);
        a.press = if a.view.on_grip(x, y) {
            let (right, bottom) = a.dock.grip();
            let pin = (if right { win.0 } else { win.0 + w }, if bottom { win.1 } else { win.1 + h });
            Press::Size { pin, dist: distance(m, pin), zoom: a.zoom }
        } else {
            Press::Down { mouse: m, win }
        };
    });
}

fn moved(mtm: MainThreadMarker) {
    let m = mouse(mtm);
    let zoom = with(|a| {
        if let Press::Down { mouse, win } = a.press {
            if distance(m, mouse) >= 5.0 { a.press = Press::Drag { mouse, win }; }
        }
        match a.press {
            Press::Drag { mouse, win } => {
                a.free = Some((win.0 + m.0 - mouse.0, win.1 + m.1 - mouse.1));
                a.anchor = m; // табло переезжает на тот монитор, где мышь
                a.view.touch();
                None
            }
            Press::Size { pin, dist, zoom } => Some((zoom * distance(m, pin) / dist, pin)),
            _ => None,
        }
    }).flatten();
    if let Some((z, pin)) = zoom {
        set_zoom(z, mtm);
        with(|a| {
            // У нижнего края неподвижен правый угол: левый край едет следом
            if let (Edge::Bottom, Some((_, v, _))) = (a.dock.edge, screen_at(mtm, a.anchor)) { a.dock.along = (pin.0 - a.size().0 - v.l).max(0); }
        });
    }
    pump();
}

fn released((x, y): (f32, f32), mtm: MainThreadMarker) {
    let was = with(|a| std::mem::replace(&mut a.press, Press::None)).unwrap_or(Press::None);
    match was {
        Press::Down { .. } => match with(|a| { let n = a.now(); a.view.click(x, y, n) }) {
            Some(Click::Act(_)) => pump(),
            Some(Click::Open(url)) => open(&url),
            Some(Click::Last) => fetch(true),
            Some(Click::Update) => update_or_check(),
            Some(Click::Sound) => {
                let on = with(|a| a.view.volume.unwrap_or(0.0) > 0.0).unwrap_or(false);
                set_volume(if on { 0 } else { setting("LastVolume", VOLUME) });
            }
            _ => {}
        },
        Press::Drag { .. } => {
            with(|a| {
                let (Some((x, y)), Some((_, v, _))) = (a.free.take(), screen_at(mtm, a.anchor)) else { return };
                let (w, h) = a.size();
                a.dock = Dock::drop(v, x, y, w, h);
                a.glide = Some((x, y, a.now()));
                a.view.touch();
            });
            save();
            // Табло могло уехать из-под мыши
            hover(false);
        }
        Press::Size { .. } => save(),
        Press::None => {}
    }
}

/// Не меньше читаемого и не больше экрана, даже раскрытым.
fn set_zoom(z: f32, mtm: MainThreadMarker) {
    with(|a| {
        let Some((_, v, _)) = screen_at(mtm, a.anchor) else { return };
        let m = MARGIN * 2.0;
        let fit = ((v.r - v.l) as f32 / (W + m)).min((v.b - v.t) as f32 / (a.view.full_height() + m));
        a.zoom = z.min(fit).clamp(*ZOOM.start(), *ZOOM.end());
        a.view.touch();
    });
    pump();
}

/// Размер из меню: применить, запомнить и сразу показать, что получилось.
fn resize_to(z: f32, mtm: MainThreadMarker) {
    set_zoom(z, mtm);
    save();
    if let Some(x) = with(|a| if a.view.visible() { Act::Redraw } else { let n = a.now(); a.view.deck.current(n) }) { act(x); }
}

fn save() {
    let Some((z, d, p)) = with(|a| (a.zoom, a.dock, a.anchor)) else { return };
    set_setting("Zoom", (z * 100.0).round() as isize);
    set_setting("Edge", d.code() as isize);
    set_setting("Along", d.along as isize);
    set_setting("ScreenX", p.0 as isize);
    set_setting("ScreenY", p.1 as isize);
}

fn setting(name: &str, default: isize) -> isize {
    let (d, k) = (NSUserDefaults::standardUserDefaults(), NSString::from_str(name));
    if d.objectForKey(&k).is_none() { default } else { d.integerForKey(&k) }
}
fn set_setting(name: &str, v: isize) { NSUserDefaults::standardUserDefaults().setInteger_forKey(v, &NSString::from_str(name)); }

/// Проиграть звук, оборвав прежний; None - тишина.
fn play(snd: Option<(Vec<i16>, u32)>) {
    if let Some(old) = with(|a| a.sound.take()).flatten() { old.stop(); }
    let Some((pcm, rate)) = snd else { return };
    let data = NSData::with_bytes(&sound::wav(&pcm, rate));
    if let Some(s) = NSSound::initWithData(NSSound::alloc(), &data) {
        s.play();
        with(|a| a.sound = Some(s));
    }
}

fn set_volume(percent: isize) {
    if percent > 0 { set_setting("LastVolume", percent); }
    set_setting("Volume", percent);
    let snd = with(|a| {
        a.view.volume = Some(percent as f32 / 100.0);
        a.view.try_sound();
        a.view.sound.take()
    }).flatten();
    play(snd);
    pump();
}

// ---------------------------------------------------------------- обновления

fn pack(v: Version) -> isize { (v.0 << 20 | (v.1 & 0x3FF) << 10 | v.2 & 0x3FF) as isize }

/// Скачивание - в браузере, руками человека: сама программа ничего не ставит.
fn update_or_check() {
    match with(|a| a.update).flatten() {
        Some(v) => open(&updates::page(v)),
        None => fetch_update(true),
    }
}

fn fetch_update(asked: bool) {
    let Some(ses) = with(|a| { a.next_update = a.now() + UPDATE_EVERY_MS; a.session.clone() }) else { return };
    get(&ses, &updates::url(), move |body| {
        let found = body.and_then(|b| updates::newer(&b, updates::current()));
        if let Some(v) = found { with(|a| a.update = v); }
        match (found, asked) {
            (Some(Some(_)), true) => show(UPDATE),
            (Some(None), true) => show(UP_TO_DATE),
            (None, true) => show(NO_DATA),
            (Some(Some(v)), false) => { let new = setting("ToldUpdate", 0) != pack(v); with(|a| a.announce = new); }
            _ => {}
        }
    });
}

/// Завести кадры, если есть что рисовать, и попросить недостающий логотип.
fn pump() {
    let code = with(|a| {
        let code = a.view.wants_logo();
        if a.view.visible() || a.view.animating(a.now()) {
            if a.frames.is_none() { a.frames = Some(timer(&a.delegate, sel!(frame:), FRAME_MS as f64 / 1000.0)); }
            if a.tick.is_none() { a.tick = Some(timer(&a.delegate, sel!(tick:), 0.25)); }
        }
        code
    }).flatten();
    if let Some(code) = code { fetch_logo(code, 0); }
}

fn frame() {
    let Some((panel, card, anchor)) = with(|a| (a.panel.clone(), a.card.clone(), a.anchor)) else { return };
    let mtm = panel.mtm();
    let Some((screen, v, _)) = screen_at(mtm, anchor) else { return };
    let backing = screen.backingScaleFactor();
    let r = with(|a| {
        let now = a.now();
        a.view.grip = Some(a.dock.grip());
        if a.glide.is_some_and(|g| now >= g.2 + GLIDE_MS) { a.glide = None; }
        let s = a.view.step(now, backing as f32 * a.zoom);
        let hidden = matches!(s, Step::Hidden);
        if hidden || (!a.view.animating(now) && a.glide.is_none()) {
            if let Some(t) = a.frames.take() { t.invalidate(); }
        }
        let Step::Draw { pos } = s else {
            if let Some(t) = a.tick.take() { t.invalidate(); }
            a.glide = None;
            return None;
        };
        a.pos = pos;
        let (w, h) = a.size();
        let c = if let Some((x, y)) = a.free {
            Slice { x, y, sx: 0, sy: 0, w, h }
        } else if let Some((x0, y0, at)) = a.glide {
            let (x, y) = a.dock.place(v, w, h);
            let q = 1.0 - (now.saturating_sub(at) as f32 / GLIDE_MS as f32).min(1.0);
            let go = |a: i32, b: i32| b + ((a - b) as f32 * q * q * q) as i32;
            Slice { x: go(x0, x), y: go(y0, y), sx: 0, sy: 0, w, h }
        } else {
            a.dock.slide(v, w, h, pos)
        };
        Some((c, a.view.canvas.w as f64 / backing, a.view.canvas.h as f64 / backing, a.view.sound.take()))
    });
    let Some(Some((c, w, h, snd))) = r else { panel.orderOut(None); return };
    if snd.is_some() { play(snd); }
    // Окно - ровно видимый кусок, картинка сдвинута внутри него: на соседний монитор ничего не вылезает
    let want = NSRect::new(NSPoint::new(c.x as f64, top(mtm) - (c.y + c.h) as f64), NSSize::new(c.w as f64, c.h as f64));
    if panel.frame() != want { panel.setFrame_display(want, false); }
    card.setFrame(NSRect::new(NSPoint::new(-c.sx as f64, c.h as f64 - h + c.sy as f64), NSSize::new(w, h)));
    card.setNeedsDisplay(true);
    if !panel.isVisible() { panel.orderFrontRegardless(); }
}

fn bitmap(c: &crate::canvas::Canvas) -> Option<Retained<NSBitmapImageRep>> {
    if c.w == 0 || c.h == 0 { return None; }
    unsafe {
        let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), c.w as isize, c.h as isize, 8, 4, true, false,
            NSDeviceRGBColorSpace, NSBitmapFormat(0), c.w as isize * 4, 32,
        )?;
        let dst = rep.bitmapData();
        if dst.is_null() { return None; }
        // 0xAARRGGBB -> байты R, G, B, A: этот порядок понимают все версии системы
        for (i, p) in c.px.iter().enumerate() {
            (dst.add(i * 4) as *mut [u8; 4]).write([(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]);
        }
        Some(rep)
    }
}

// ---------------------------------------------------------------- сеть

fn session() -> Retained<NSURLSession> {
    let c = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    c.setURLCache(None);
    c.setRequestCachePolicy(NSURLRequestCachePolicy::ReloadIgnoringLocalCacheData);
    c.setTimeoutIntervalForRequest(10.0);
    // Ответы приходят сразу в главный поток
    unsafe { NSURLSession::sessionWithConfiguration_delegate_delegateQueue(&c, None, Some(&NSOperationQueue::mainQueue())) }
}

/// GET; ответ (или None) придёт в главный поток.
fn get(ses: &NSURLSession, url: &str, done: impl Fn(Option<Vec<u8>>) + 'static) {
    let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) else { return done(None) };
    let block = RcBlock::new(move |data: *mut NSData, resp: *mut NSURLResponse, _e: *mut NSError| {
        let ok = unsafe { resp.as_ref() }
            .and_then(|r| r.downcast_ref::<NSHTTPURLResponse>())
            .is_some_and(|r| r.statusCode() == 200);
        done(unsafe { data.as_ref() }.filter(|_| ok).map(|d| d.to_vec()));
    });
    unsafe { ses.dataTaskWithURL_completionHandler(&url, &block) }.resume();
}

/// Пробует источники логотипа по очереди.
fn fetch_logo(code: String, n: usize) {
    let urls = logo::urls(&code);
    let Some(ses) = with(|a| a.session.clone()) else { return };
    let url = urls[n].clone();
    get(&ses, &url, move |png| {
        if png.is_none() && n + 1 < urls.len() { return fetch_logo(code.clone(), n + 1); }
        with(|a| a.view.set_logo(&code, png));
        pump();
    });
}

fn fetch(last: bool) {
    let Some((ses, base)) = with(|a| { if !last { a.busy = true; } (a.session.clone(), a.base.clone()) }) else { return };
    let path = if last { "/flights/history" } else { "/flights" };
    get(&ses, &format!("{base}{path}"), move |body| {
        let flights = body.and_then(|b| parse(&b));
        let x = with(|a| {
            let now = a.now();
            if last {
                let f = flights.and_then(|v| v.into_iter().next());
                return a.view.deck.show(f.map_or(NO_DATA, |f| Card::Flight { f, past: true }), now);
            }
            a.busy = false;
            match flights {
                Some(v) => a.view.deck.poll(v, now, false),
                None => { a.retry_at = now + POLL_ERROR_MS as u64; Act::None }
            }
        });
        if let Some(x) = x { act(x); }
        // О новой версии говорим один раз и только когда табло свободно
        let tell = with(|a| {
            let free = a.announce && !a.view.deck.paused && a.view.deck.card.is_none();
            if free { a.announce = false; }
            a.update.filter(|_| free)
        }).flatten();
        if let Some(v) = tell { set_setting("ToldUpdate", pack(v)); show(UPDATE); }
    });
}

fn open(url: &str) {
    if let Some(u) = NSURL::URLWithString(&NSString::from_str(url)) { NSWorkspace::sharedWorkspace().openURL(&u); }
}

// ---------------------------------------------------------------- автозапуск (LaunchAgent)

fn home(p: &str) -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(p) }

fn support(name: &str) -> PathBuf { home("Library/Application Support/Florentin Planes").join(name) }

fn touch(name: &str) {
    let _ = std::fs::create_dir_all(support(""));
    let _ = std::fs::write(support(name), "");
}

/// Запуск прямо из загрузок: macOS подсовывает временный путь, прописывать его в автозапуск нельзя.
fn translocated() -> bool {
    std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains("/AppTranslocation/"))
}

fn agent() -> PathBuf { home("Library/LaunchAgents").join(format!("{BUNDLE_ID}.plist")) }
fn autostart() -> bool { agent().exists() }

/// Постоянный путь к программе. Если macOS запустила временную копию, берём ту, что лежит в «Программах».
fn installed() -> Option<PathBuf> {
    if !translocated() { return std::env::current_exe().ok(); }
    [PathBuf::from("/Applications"), home("Applications")].into_iter()
        .map(|d| d.join("Florentin Planes.app/Contents/MacOS/FlorentinPlanes")).find(|p| p.exists())
}

/// Получилось ли.
fn set_autostart(on: bool) -> bool {
    if !on { let _ = std::fs::remove_file(agent()); return !autostart(); }
    let Some(exe) = installed() else { return false };
    let exe = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;");
    let _ = std::fs::create_dir_all(home("Library/LaunchAgents"));
    std::fs::write(agent(), format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>{BUNDLE_ID}</string>
  <key>ProgramArguments</key><array><string>{exe}</string><string>{LOGIN}</string></array>
  <key>RunAtLoad</key><true/>
</dict></plist>
"#)).is_ok()
}
