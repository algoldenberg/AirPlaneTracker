//! macOS: чистый AppKit - панель без рамки, значок в строке меню, NSURLSession. Без webview.
//! Всё живёт в главном потоке, поэтому состояние - в thread_local.

use crate::{core::*, logo, view::*};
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
const T_PAUSE: isize = 2;
const T_AUTO: isize = 3;
const T_FLAP: isize = 4;
const T_PIXEL: isize = 5;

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
    _status: Retained<NSStatusItem>,
    _activity: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

/// Короткое заимствование; внутри нельзя звать то, что само придёт в `with`.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

impl App {
    fn now(&self) -> u64 { self.start.elapsed().as_millis() as u64 }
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
            if let Some(Some(rep)) = with(|a| bitmap(&a.view.canvas)) { rep.drawInRect(self.bounds()); }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, e: &NSEvent) {
            let p = self.convertPoint_fromView(e.locationInWindow(), None);
            match with(|a| { let n = a.now(); a.view.click(p.x as f32, p.y as f32, n) }) {
                Some(Click::Act(_)) => pump(),
                Some(Click::Open(url)) => open(&url),
                Some(Click::Last) => fetch(true),
                _ => {}
            }
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _e: &NSEvent) { hover(true); }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _e: &NSEvent) { hover(false); }
    }
);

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
        fn toggle_autostart(&self, _s: Option<&AnyObject>) { set_autostart(!autostart()); }

        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            let (paused, theme) = with(|a| (a.view.deck.paused, a.view.theme)).unwrap_or((false, Theme::Flap));
            for (tag, on) in [(T_PAUSE, paused), (T_AUTO, autostart()), (T_FLAP, theme == Theme::Flap), (T_PIXEL, theme == Theme::Pixel)] {
                if let Some(i) = menu.itemWithTag(tag) {
                    i.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
                }
            }
        }
    }

    unsafe impl NSMenuDelegate for Delegate {}
);

pub fn run() {
    let mtm = MainThreadMarker::new().expect("главный поток");
    let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(BUNDLE_ID));
    if running.count() > 1 { return; }

    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let delegate: Retained<Delegate> = unsafe { msg_send![super(Delegate::alloc(mtm).set_ivars(())), init] };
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
    let status = status_item(mtm, &delegate);
    let state = App {
        view: View::new(if support("pixel").exists() { Theme::Pixel } else { Theme::Flap }), start: Instant::now(), pos: 0.0,
        panel: panel(mtm, &card), card, delegate, session: session(), base,
        frames: None, tick: None, retry_at: 0, busy: false, _status: status,
        // Иначе App Nap растянет опрос на минуты: видимых окон у нас обычно нет. Сну Mac это не мешает.
        _activity: NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiatedAllowingIdleSystemSleep, &NSString::from_str("flight polling")),
    };
    let poll = timer(&state.delegate, sel!(poll:), POLL_MS as f64 / 1000.0);
    poll.setTolerance(1.0);
    timer(&state.delegate, sel!(corner:), CORNER_MS as f64 / 1000.0).setTolerance(0.06);
    APP.with(|a| *a.borrow_mut() = Some(state));

    // Пока .app не перенесли из загрузок, автозапуск не включить - подсказка появится и на следующем старте
    let temp = translocated();
    if !support("ran").exists() {
        if !temp { touch("ran"); }
        set_autostart(true);
        show(if temp { Card::Words("MOVE ME TO", "APPLICATIONS") } else { WAITING });
    } else if autostart() {
        set_autostart(true); // .app могли перенести - обновляем путь
    }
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
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add("Pause notifications", sel!(togglePause:), T_PAUSE);
    add("Start at login", sel!(toggleAutostart:), T_AUTO);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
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

/// Мышь в левом верхнем углу главного экрана. Опрос пять раз в секунду дешевле, чем ловить каждое движение.
fn corner(mtm: MainThreadMarker) {
    let Some(screen) = NSScreen::screens(mtm).firstObject() else { return };
    let (f, p) = (screen.frame(), NSEvent::mouseLocation());
    let (dx, dy) = (p.x - f.origin.x, f.origin.y + f.size.height - p.y);
    let inside = (0.0..CORNER).contains(&dx) && (-1.0..CORNER).contains(&dy);
    if let Some(x) = with(|a| { let n = a.now(); a.view.deck.corner(inside, n) }) { act(x); }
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
    let Some((panel, card)) = with(|a| (a.panel.clone(), a.card.clone())) else { return };
    let Some(screen) = NSScreen::screens(panel.mtm()).firstObject() else { return };
    let scale = screen.backingScaleFactor();
    let r = with(|a| {
        let now = a.now();
        let s = a.view.step(now, scale as f32);
        if !a.view.animating(now) || matches!(s, Step::Hidden) {
            if let Some(t) = a.frames.take() { t.invalidate(); }
        }
        match s {
            Step::Hidden => { if let Some(t) = a.tick.take() { t.invalidate(); } None }
            Step::Draw { pos } => { a.pos = pos; Some((pos as f64, a.view.canvas.w as f64 / scale, a.view.canvas.h as f64 / scale)) }
        }
    });
    let Some(Some((pos, w, h))) = r else { panel.orderOut(None); return };
    // Окно стоит у левого края, выезжает картинка внутри него: на соседний монитор не залезет
    let v = screen.visibleFrame();
    let want = NSRect::new(NSPoint::new(v.origin.x, v.origin.y + v.size.height - h), NSSize::new(w, h));
    if panel.frame() != want { panel.setFrame_display(want, false); }
    card.setFrame(NSRect::new(NSPoint::new(-w * (1.0 - pos), 0.0), NSSize::new(w, h)));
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

fn set_autostart(on: bool) {
    if !on { let _ = std::fs::remove_file(agent()); return; }
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;");
    if translocated() { return; }
    let _ = std::fs::create_dir_all(home("Library/LaunchAgents"));
    let _ = std::fs::write(agent(), format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>{BUNDLE_ID}</string>
  <key>ProgramArguments</key><array><string>{exe}</string></array>
  <key>RunAtLoad</key><true/>
</dict></plist>
"#));
}
