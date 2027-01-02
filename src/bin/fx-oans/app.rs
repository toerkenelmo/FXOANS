//! The FX OANS window: the map server, the aircraft it serves, the options and the log, on one
//! dark page (ui.html) in a web view. It lives in the notification area while serving, so
//! closing the window does not stop the maps a flight is using.

use crate::instance::{self, Instance};
use amdbgen::bridge::a350_oans;
use amdbgen::bridge::desktop::{self, MapState, Sim, SimVersion};
use amdbgen::bridge::service::{self, Running};
use amdbgen::bridge::settings::{dir_size, Settings};
use amdbgen::bridge::updater;
use native_windows_gui as nwg;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NAME: &str = "FX OANS";
/// FX OANS's own version; the bridge inside it keeps the version its airports are marked with.
const APP_VERSION: &str = "0.0.11";

/// A list of airports is being built: one at a time.
static LIST_BUILDING: AtomicBool = AtomicBool::new(false);

/// State shared with the threads that do slow work and with the log sink.
#[derive(Default)]
struct Shared {
    lines: Mutex<Vec<String>>,
    started: Mutex<Option<anyhow::Result<Running>>>,
    aircraft: Mutex<Option<Value>>,
    /// Clicks on the page, as it sends them.
    commands: Mutex<Vec<String>>,
    /// Things to put in front of the user.
    say: Mutex<Vec<String>>,
    cache_bytes: Mutex<Option<u64>>,
    /// A newer version, ready to be installed.
    update: Mutex<Option<updater::Setup>>,
    notice: Mutex<Option<nwg::NoticeSender>>,
    log_file: Mutex<Option<File>>,
}

impl Shared {
    fn wake(&self) {
        if let Some(n) = self.notice.lock().unwrap().as_ref() {
            n.notice();
        }
    }
}

fn log_path() -> PathBuf {
    amdbgen::bridge::settings::app_dir().join("bridge.log")
}

/// Send the bridge's status lines to the window and to `bridge.log`.
fn install_sink(shared: &Arc<Shared>, fresh: bool) {
    let path = log_path();
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    let too_big = std::fs::metadata(&path).map_or(false, |m| m.len() > 2_000_000);
    let file = if fresh && too_big { File::create(&path).ok() } else { OpenOptions::new().create(true).append(true).open(&path).ok() };
    *shared.log_file.lock().unwrap() = file;
    let sh = shared.clone();
    amdbgen::term::set_sink(Box::new(move |label, msg| {
        let mark = match label {
            "success" => "✓",
            "warn" => "!",
            "error" => "✗",
            "start" => "▶",
            _ => "·",
        };
        let now = chrono::Local::now();
        let line = format!("{}  {mark} {msg}", now.format("%H:%M:%S"));
        if let Some(f) = sh.log_file.lock().unwrap().as_mut() {
            let _ = writeln!(f, "{} {}", now.format("%Y-%m-%d"), line);
        }
        sh.lines.lock().unwrap().push(line);
        sh.wake();
    }));
    amdbgen::term::init(false);
}

/// Write every panic to `bridge.log` before it unwinds. Window and web-view callbacks cannot
/// carry a panic across their C boundary, so one used to abort the whole program with no trace
/// (Windows showed only exception 0xc0000409). This records where it happened; `catch_unwind`
/// around those callbacks then keeps the program alive. Writes straight to the file, bypassing
/// the shared mutexes, so a poisoned lock cannot turn into a second panic here.
fn install_panic_logging() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".to_string());
        let loc = info.location().map_or_else(String::new, |l| format!(" ({}:{})", l.file(), l.line()));
        let now = chrono::Local::now();
        let line = format!("{}  ✗ internal error caught: {msg}{loc}\n", now.format("%Y-%m-%d %H:%M:%S"));
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path()) {
            let _ = f.write_all(line.as_bytes());
        }
    }));
}

// --------------------------------------------------------------------------------------
// Command-line steps for the installer. No window; results go to bridge.log.

fn install_map_everywhere() -> i32 {
    let sims = desktop::detect_sims();
    if sims.is_empty() {
        amdbgen::term::warn("No Microsoft Flight Simulator found; the A220 map can be installed later from FX OANS");
        return 0;
    }
    let mut failed = false;
    for sim in sims {
        match desktop::install_a220_map(&sim.community) {
            Ok(notes) => notes.iter().for_each(|n| amdbgen::term::success(&format!("{}: {n}", sim.name))),
            Err(e) => {
                failed = true;
                amdbgen::term::error(&format!("{}: {e:#}", sim.name));
            }
        }
    }
    i32::from(failed)
}

/// `--install-a320-oans` installs the A320 OANS wherever the Fenix A320 is; with `update`
/// (`--update-a320-oans`) it only brings existing copies up to this version.
fn install_a320_oans_everywhere(update: bool) -> i32 {
    let mut failed = false;
    for sim in desktop::detect_sims() {
        let wanted = if update { desktop::a320_oans_state(&sim.community) != MapState::NotInstalled } else { desktop::a320_oans_fits(&sim.community) };
        if !wanted {
            continue;
        }
        match desktop::install_a320_oans(&sim.community) {
            Ok(notes) => notes.iter().for_each(|n| amdbgen::term::success(&format!("{}: {n}", sim.name))),
            Err(e) => {
                failed = true;
                amdbgen::term::error(&format!("{}: {e:#}", sim.name));
            }
        }
    }
    i32::from(failed)
}

/// `--install-a330-oans` installs the A330 OANS wherever the Headwind A330 is; with `update`
/// (`--update-a330-oans`) it only brings existing copies up to this version.
fn install_a330_oans_everywhere(update: bool) -> i32 {
    let mut failed = false;
    for sim in desktop::detect_sims() {
        let wanted = if update { desktop::a330_oans_state(&sim.community) != MapState::NotInstalled } else { desktop::a330_oans_fits(&sim.community) };
        if !wanted {
            continue;
        }
        match desktop::install_a330_oans(&sim.community) {
            Ok(notes) => notes.iter().for_each(|n| amdbgen::term::success(&format!("{}: {n}", sim.name))),
            Err(e) => {
                failed = true;
                amdbgen::term::error(&format!("{}: {e:#}", sim.name));
            }
        }
    }
    i32::from(failed)
}

fn uninstall(relaunched: bool) -> i32 {
    instance::ask_to_quit(Duration::from_secs(10));
    let problems = desktop::uninstall_cleanup();
    let needs_admin = problems.iter().any(|p| p.contains("administrator"));
    for p in &problems {
        amdbgen::term::warn(p);
    }
    // The redirect and the certificate are the only machine-wide changes; ask once, and
    // never from a copy that is already elevated or was itself relaunched.
    if needs_admin && !relaunched && !instance::is_elevated() {
        instance::run_elevated("--uninstall --relaunched", true);
    }
    0
}

/// `--setup-navigraph on|off`: A350/A380X support, for the installer and the option.
/// Asks Windows for administrator rights when this copy does not have them.
fn setup_navigraph(on: bool, relaunched: bool) -> i32 {
    if instance::is_elevated() || relaunched {
        // Do the work here, whatever happens: a copy that has been elevated once must
        // never start another, or a failure repeats itself in an endless chain.
        if let Err(e) = desktop::setup_navigraph(on) {
            amdbgen::term::error(&format!("A350/A380X setup failed: {e:#}. If security software protects the hosts file, allow FX OANS to change it and try again."));
            return 1;
        }
    } else if !instance::run_elevated(if on { "--setup-navigraph on --relaunched" } else { "--setup-navigraph off --relaunched" }, true) {
        amdbgen::term::warn("Administrator permission was not given, so A350/A380X support was not changed");
        return 1;
    }
    // On, the certificate is trusted and the address is pointed here when serving starts;
    // off, nothing of it is left.
    let done = if on { desktop::certificate_ready() } else { !desktop::navigraph_ready() };
    if done {
        if on {
            desktop::patch_a350_everywhere().iter().for_each(|n| amdbgen::term::success(n));
        }
        let mut s = Settings::load().unwrap_or_default();
        s.navigraph_redirect = on;
        let _ = s.save();
        amdbgen::term::success(if on { "A350/A380X support set up" } else { "A350/A380X support removed" });
    }
    i32::from(!done)
}

/// `--setup-fenix-charts on|off`: the Fenix A320's tablet charts, for the installer and
/// the option. Asks Windows for administrator rights when this copy does not have them.
fn setup_fenix_charts(on: bool, relaunched: bool) -> i32 {
    if instance::is_elevated() || relaunched {
        // As above: an elevated copy never starts another.
        if let Err(e) = desktop::setup_fenix_charts(on) {
            amdbgen::term::error(&format!("Fenix A320 tablet charts setup failed: {e:#}. If security software protects the hosts file, allow FX OANS to change it and try again."));
            return 1;
        }
    } else if !instance::run_elevated(if on { "--setup-fenix-charts on --relaunched" } else { "--setup-fenix-charts off --relaunched" }, true) {
        amdbgen::term::warn("Administrator permission was not given, so the Fenix A320's tablet charts were not changed");
        return 1;
    }
    let done = if on { desktop::certificate_ready() } else { !desktop::fenix_charts_ready() };
    if done {
        let mut s = Settings::load().unwrap_or_default();
        s.fenix_charts = on;
        let _ = s.save();
        amdbgen::term::success(if on {
            "Fenix A320 tablet charts set up: its Navigraph sign-in links to FX OANS while it serves"
        } else {
            "Fenix A320 tablet charts removed: its tablet uses Navigraph again"
        });
    }
    i32::from(!done)
}

/// `--update-maps`, after an update: bring the maps that are in the aircraft up to this version,
/// and leave those that were switched off alone.
fn update_maps() -> i32 {
    let now = look_at_aircraft(&Settings::load().unwrap_or_default(), false);
    let on = now.as_array().into_iter().flatten().filter(|a| a["on"] == true).filter_map(|a| a["id"].as_str());
    let problems = on.filter(|id| *id != "navigraph").filter_map(|id| change_aircraft(id, true)).count();
    i32::from(problems > 0)
}

/// Look for a newer version now and then, and have it ready. Waits while a simulator runs: an
/// update must not take the map from a flight.
fn keep_updated(shared: Arc<Shared>) {
    let busy = || desktop::sim_running() || LIST_BUILDING.load(Ordering::Relaxed);
    let mut wait = 20;
    loop {
        std::thread::sleep(Duration::from_secs(wait));
        wait = 60;
        if busy() || !Settings::load().unwrap_or_default().auto_update {
            continue;
        }
        wait = 6 * 3600;
        let found = updater::check(APP_VERSION).and_then(|r| match r {
            Some(r) if !updater::tried(&r) => {
                amdbgen::term::info(&format!("Downloading FX OANS {}", r.version));
                updater::download(&r).map(Some)
            }
            _ => Ok(None),
        });
        match found {
            Ok(None) => {}
            Ok(Some(setup)) => {
                while busy() {
                    std::thread::sleep(Duration::from_secs(30));
                }
                *shared.update.lock().unwrap() = Some(setup);
                shared.wake();
            }
            Err(e) => {
                amdbgen::term::warn(&format!("Could not look for a new version: {e:#}"));
                wait = 1800;
            }
        }
    }
}

fn quit_running() -> i32 {
    i32::from(!instance::ask_to_quit(Duration::from_secs(15)))
}

pub fn main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let shared = Arc::new(Shared::default());
    let headless = has("--install-a220")
        || has("--install-a320-oans")
        || has("--update-a320-oans")
        || has("--update-maps")
        || has("--install-toolbar")
        || has("--uninstall-toolbar")
        || has("--uninstall")
        || has("--quit")
        || has("--run-at-login")
        || has("--adopt")
        || has("--install-oans")
        || has("--setup-navigraph")
        || has("--setup-fenix-charts");
    install_sink(&shared, !headless);
    install_panic_logging();

    if has("--quit") {
        return quit_running();
    }
    if has("--update-maps") {
        return update_maps();
    }
    if has("--install-a220") {
        return install_map_everywhere();
    }
    if has("--install-a320-oans") || has("--update-a320-oans") {
        return install_a320_oans_everywhere(has("--update-a320-oans"));
    }
    if has("--install-a330-oans") || has("--update-a330-oans") {
        return install_a330_oans_everywhere(has("--update-a330-oans"));
    }
    // For the Airport Map toolbar window's installer, which has no bridge of its own.
    if let Some(i) = args.iter().position(|a| a == "--install-toolbar") {
        let Some(package) = args.get(i + 1) else {
            amdbgen::term::error("--install-toolbar needs the Airport Map package's folder");
            return 2;
        };
        return match desktop::install_toolbar_oans_everywhere(std::path::Path::new(package)) {
            Ok(notes) => {
                notes.iter().for_each(|n| amdbgen::term::success(n));
                0
            }
            Err(e) => {
                amdbgen::term::error(&format!("Airport Map: {e:#}"));
                1
            }
        };
    }
    if has("--uninstall-toolbar") {
        desktop::remove_toolbar_oans_everywhere().iter().for_each(|p| amdbgen::term::warn(p));
        return 0;
    }
    let relaunched = has("--relaunched");
    if has("--uninstall") {
        return uninstall(relaunched);
    }
    if let Some(i) = args.iter().position(|a| a == "--setup-navigraph") {
        return setup_navigraph(args.get(i + 1).map_or(true, |v| v != "off"), relaunched);
    }
    if has("--setup-fenix-charts") {
        // Charts are no longer served: an installer that still asks for them gets them put back.
        return setup_fenix_charts(false, relaunched);
    }
    // Our own map into every A350 and A380 there is.
    if has("--install-oans") {
        let problems = a350_oans::ALL.into_iter().filter_map(|a| change_aircraft(a.id, true)).count();
        return i32::from(problems > 0);
    }
    // Installed over AMDB Bridge: the start-up entries it made start this program instead.
    if has("--adopt") {
        // The Navigraph address is only for FlyByWire's A380X now that the iniBuilds aircraft
        // have our own map; without one it would ask for administrator rights for nothing.
        let mut s = Settings::load().unwrap_or_default();
        if s.navigraph_redirect && !desktop::detect_sims().iter().any(|sim| desktop::a380x_in_community(&sim.community)) {
            s.navigraph_redirect = false;
            let _ = s.save();
            amdbgen::term::info("The aircraft's original maps are switched off: no FlyByWire A380X found");
        }
        return match std::env::current_exe().map_err(anyhow::Error::from).and_then(|exe| desktop::adopt_startup(&exe)) {
            Ok(()) => 0,
            Err(e) => {
                amdbgen::term::error(&format!("start-up entries: {e:#}"));
                1
            }
        };
    }
    if let Some(i) = args.iter().position(|a| a == "--run-at-login") {
        let on = args.get(i + 1).map_or(true, |v| v != "off");
        return match std::env::current_exe().map_err(anyhow::Error::from).and_then(|exe| desktop::set_run_at_login(on, &exe)) {
            Ok(()) => 0,
            Err(e) => {
                amdbgen::term::error(&format!("{e:#}"));
                1
            }
        };
    }

    let tray_only = has("--tray");
    // The Navigraph options point Navigraph's hosts at this computer while serving and
    // back when the app closes, and both need administrator rights: they are asked for
    // once, here, for the whole session. A copy already running is shown instead, and a
    // relaunched copy never relaunches again (see `setup_navigraph`).
    if !relaunched && !instance::is_elevated() && !instance::running() {
        let s = Settings::load().unwrap_or_default();
        if s.navigraph_redirect {
            let mut again: Vec<String> = args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect();
            again.push("--relaunched".into());
            if instance::run_elevated(&again.join(" "), false) {
                return 0;
            }
            amdbgen::term::warn("Administrator permission was not given, so Navigraph's addresses are not pointed at this computer this time");
        }
    }
    // A copy relaunched as administrator waits for the one it replaces to close.
    let Some(inst) = Instance::acquire(if relaunched { Duration::from_secs(15) } else { Duration::ZERO }) else {
        // Already running: bring that window forward instead of opening a second one.
        // Started by Windows or the simulator, stay quiet.
        if !tray_only {
            instance::ask_to_show();
        }
        return 0;
    };

    if let Err(e) = nwg::init() {
        amdbgen::term::error(&format!("could not start the window system: {e}"));
        return 1;
    }
    let mut font = nwg::Font::default();
    let _ = nwg::Font::builder().family("Segoe UI").size(17).build(&mut font);
    nwg::Font::set_global_default(Some(font));

    let app = match App::build(shared, inst, !tray_only) {
        Ok(app) => app,
        Err(e) => {
            nwg::simple_message(NAME, &format!("The window could not be opened. Is the Microsoft Edge WebView2 Runtime installed?\n\n{e:#}"));
            return 1;
        }
    };
    app.after_open(has("--serve"));
    nwg::dispatch_thread_events();
    app.shutdown();
    0
}

// --------------------------------------------------------------------------------------

/// One aircraft (or X-Plane) on the page, worked out on a background thread: looking through
/// a well-stocked Community folder takes a while.
fn look_at_aircraft(settings: &Settings, serving_redirect: bool) -> Value {
    let sims = desktop::detect_sims();
    let mut out = Vec::new();
    let item = |id: &str, on: bool, can: bool, state: &str, version: Option<String>| json!({"id":id,"on":on,"can":can,"state":state,"version":version});
    // Fitted anywhere, installed anywhere: with two simulators a switch works on both.
    let over = |id: &str, fits: &dyn Fn(&Sim) -> bool, state: &dyn Fn(&Sim) -> MapState, present: &dyn Fn(&Sim) -> bool| {
        let installed = sims.iter().find_map(|s| match state(s) {
            MapState::Installed(v) | MapState::Outdated { installed: v, .. } => Some(v),
            MapState::NotInstalled => None,
        });
        let fits = sims.iter().any(fits);
        let status = if installed.is_some() { "on" } else if fits { "off" } else if sims.iter().any(present) { "unfit" } else { "absent" };
        item(id, installed.is_some(), fits || installed.is_some(), status, installed)
    };
    for a in a350_oans::ALL {
        let here: Vec<_> = sims.iter().filter(|s| a350_oans::panel(&s.community, a).is_some()).collect();
        let ours = here.iter().find_map(|s| a350_oans::state(&s.community, a));
        out.push(item(a.id, ours.is_some(), !here.is_empty(), if ours.is_some() { "on" } else if here.is_empty() { "absent" } else { "off" }, ours));
    }
    let nav = settings.navigraph_redirect;
    out.push(item("navigraph", nav, true, if !nav { "off" } else if serving_redirect { "ready" } else if instance::is_elevated() { "atstart" } else { "rights" }, None));
    out.push(over("a220", &|_| true, &|s| desktop::a220_map_state(&s.community), &|_| true));
    out.push(over("a320", &|s| desktop::a320_oans_fits(&s.community), &|s| desktop::a320_oans_state(&s.community), &|s| desktop::fenix_in_community(&s.community)));
    out.push(over("a330", &|s| desktop::a330_oans_fits(&s.community), &|s| desktop::a330_oans_state(&s.community), &|s| !amdbgen::bridge::patcher::scan_a330_oans(&s.community).is_empty()));
    Value::Array(out)
}

/// Put an aircraft's map in, or take it out, in every simulator that has the aircraft.
/// Runs on its own thread. Returns what to say when nothing could be done.
fn change_aircraft(id: &str, on: bool) -> Option<String> {
    let ours = a350_oans::ALL.into_iter().find(|a| a.id == id);
    if ours.is_some() && desktop::sim_running() {
        return Some("Close Microsoft Flight Simulator first / Schließe zuerst den Microsoft Flight Simulator.".into());
    }
    let (mut done, mut problem) = (0, None);
    for sim in desktop::detect_sims() {
        let c = &sim.community;
        let removed = |r: anyhow::Result<bool>| r.map(|was| if was { vec!["removed".to_string()] } else { Vec::new() });
        if let Some(a) = ours {
            if a350_oans::panel(c, a).is_none() {
                continue;
            }
        }
        let result = match (id, on) {
            (_, true) if ours.is_some() => a350_oans::install(c, ours.unwrap()),
            (_, false) if ours.is_some() => a350_oans::remove(c, ours.unwrap()).map(|_| vec!["OANS removed".to_string()]),
            ("a220", true) => desktop::install_a220_map(c),
            ("a220", false) => removed(desktop::remove_a220_map(c)),
            ("a320", true) if !desktop::a320_oans_fits(c) => continue,
            ("a320", true) => desktop::install_a320_oans(c),
            ("a320", false) => removed(desktop::remove_a320_oans(c)),
            ("a330", true) if !desktop::a330_oans_fits(c) => continue,
            ("a330", true) => desktop::install_a330_oans(c),
            ("a330", false) => removed(desktop::remove_a330_oans(c)),
            _ => continue,
        };
        match result {
            Ok(notes) => {
                done += 1;
                notes.iter().for_each(|n| amdbgen::term::success(&format!("{}: {id}: {n}", sim.name)));
            }
            Err(e) => {
                amdbgen::term::error(&format!("{}: {id}: {e:#}", sim.name));
                problem = Some(format!("{e:#}"));
            }
        }
    }
    if done > 0 && desktop::sim_running() {
        amdbgen::term::info("Restart the simulator to load the change");
    }
    problem
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Stopped,
    Starting,
    Serving,
    Failed,
}

struct State {
    settings: Settings,
    running: Option<Running>,
    phase: Phase,
    error: String,
    instance: Instance,
    page: Option<wry::WebView>,
    page_ready: bool,
    waiting: Vec<String>,
    aircraft: Value,
    bytes: Option<u64>,
    busy: bool,
    next_push: Instant,
    next_scan: Instant,
    exiting: bool,
}

#[derive(Default)]
struct Ui {
    window: nwg::Window,
    icon: nwg::Icon,
    tray: nwg::TrayNotification,
    menu: nwg::Menu,
    open: nwg::MenuItem,
    serve: nwg::MenuItem,
    sep: nwg::MenuSeparator,
    exit: nwg::MenuItem,
    notice: nwg::Notice,
    timer: nwg::AnimationTimer,
    folder: nwg::FileDialog,
    list: nwg::FileDialog,
}

struct App {
    ui: Ui,
    shared: Arc<Shared>,
    state: RefCell<State>,
    handler: RefCell<Option<nwg::EventHandler>>,
}

/// The dark title bar Windows draws when a window asks for it.
fn darken(hwnd: winapi::shared::windef::HWND) {
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: winapi::shared::windef::HWND, attribute: u32, value: *const i32, size: u32) -> i32;
    }
    const USE_IMMERSIVE_DARK_MODE: u32 = 20;
    unsafe { DwmSetWindowAttribute(hwnd, USE_IMMERSIVE_DARK_MODE, &1, 4) };
}

impl App {
    fn build(shared: Arc<Shared>, instance: Instance, show: bool) -> anyhow::Result<Rc<App>> {
        let german = {
            #[link(name = "kernel32")]
            extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x07 }
        };
        let t = |de: &'static str, en: &'static str| if german { de } else { en };
        let mut ui = Ui::default();
        let res = nwg::EmbedResource::load(None)?;
        ui.icon = res.icon(1, None).unwrap_or_default();
        nwg::Window::builder().title(NAME).icon(Some(&ui.icon)).size((1020, 700)).center(true).flags(nwg::WindowFlags::MAIN_WINDOW).build(&mut ui.window)?;
        let w = &ui.window;
        nwg::TrayNotification::builder().parent(w).icon(Some(&ui.icon)).tip(Some(NAME)).build(&mut ui.tray)?;
        nwg::Menu::builder().popup(true).parent(w).build(&mut ui.menu)?;
        nwg::MenuItem::builder().text(t("FX OANS öffnen", "Open FX OANS")).parent(&ui.menu).build(&mut ui.open)?;
        nwg::MenuItem::builder().text(t("Server starten/stoppen", "Start/stop serving")).parent(&ui.menu).build(&mut ui.serve)?;
        nwg::MenuSeparator::builder().parent(&ui.menu).build(&mut ui.sep)?;
        nwg::MenuItem::builder().text(t("Beenden", "Exit")).parent(&ui.menu).build(&mut ui.exit)?;
        nwg::Notice::builder().parent(w).build(&mut ui.notice)?;
        nwg::AnimationTimer::builder().parent(w).interval(Duration::from_millis(400)).active(true).build(&mut ui.timer)?;
        nwg::FileDialog::builder().title(NAME).action(nwg::FileDialogAction::OpenDirectory).build(&mut ui.folder)?;
        nwg::FileDialog::builder().title(NAME).action(nwg::FileDialogAction::Open).filters("CSV, TXT(*.csv;*.txt)|Any(*.*)").build(&mut ui.list)?;
        let hwnd = ui.window.handle.hwnd().ok_or_else(|| anyhow::anyhow!("no window"))?;
        darken(hwnd);
        *shared.notice.lock().unwrap() = Some(ui.notice.sender());
        let now = Instant::now();
        let app = Rc::new(App {
            ui,
            shared,
            state: RefCell::new(State {
                settings: Settings::load().unwrap_or_default(),
                running: None,
                phase: Phase::Stopped,
                error: String::new(),
                instance,
                page: None,
                page_ready: false,
                waiting: Vec::new(),
                aircraft: Value::Null,
                bytes: None,
                busy: false,
                next_push: now,
                next_scan: now,
                exiting: false,
            }),
            handler: RefCell::new(None),
        });
        let page = app.build_page(hwnd as isize)?;
        app.state.borrow_mut().page = Some(page);
        app.fit_page();
        let weak = Rc::downgrade(&app);
        *app.handler.borrow_mut() = Some(nwg::full_bind_event_handler(&app.ui.window.handle, move |evt, data, h| {
            if let Some(app) = weak.upgrade() {
                // A panic here must not cross nwg's C callback boundary: that aborts the whole
                // program. Catch it (the panic hook has already logged where) and carry on.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || app.on_event(evt, &data, h)));
            }
        }));
        app.ui.window.set_visible(show);
        Ok(app)
    }

    /// The whole window is one page: the controls Windows offers have no dark form.
    fn build_page(&self, hwnd: isize) -> anyhow::Result<wry::WebView> {
        use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
        use wry::WebViewBuilderExtWindows;
        struct Parent(isize);
        impl HasWindowHandle for Parent {
            fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
                let hwnd = std::num::NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?;
                // The handle lives exactly as long as the window, which outlives the view.
                Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(hwnd))) })
            }
        }
        // Its files go beside the settings: the program's own folder may not be writable.
        let mut context = wry::WebContext::new(Some(amdbgen::bridge::settings::app_dir().join("webview")));
        let shared = self.shared.clone();
        Ok(wry::WebViewBuilder::new_with_web_context(&mut context)
            .with_html(include_str!("ui.html"))
            .with_background_color((11, 13, 16, 255))
            .with_theme(wry::Theme::Dark)
            .with_ipc_handler(move |req| {
                // Handled from the message loop, not from inside the view's own call. A panic
                // here must not cross the web view's C callback boundary (that aborts the whole
                // program), so it is caught; the panic hook has already logged where.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    shared.commands.lock().unwrap().push(req.body().clone());
                    shared.wake();
                }));
            })
            .build_as_child(&Parent(hwnd))?)
    }

    fn fit_page(&self) {
        let Some(hwnd) = self.ui.window.handle.hwnd() else { return };
        let mut r = winapi::shared::windef::RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { winapi::um::winuser::GetClientRect(hwnd, &mut r) };
        // A resize can arrive while the state is held; the next one fits the page then.
        let Ok(st) = self.state.try_borrow() else { return };
        if let Some(p) = &st.page {
            let _ = p.set_bounds(wry::Rect { position: wry::dpi::PhysicalPosition::new(0, 0).into(), size: wry::dpi::PhysicalSize::new(r.right.max(1), r.bottom.max(1)).into() });
        }
    }

    fn on_event(&self, evt: nwg::Event, data: &nwg::EventData, h: nwg::ControlHandle) {
        use nwg::Event as E;
        let ui = &self.ui;
        match evt {
            E::OnWindowClose if h == ui.window.handle => {
                // Closing the window does not stop the maps a flight is using.
                if !self.state.borrow().exiting {
                    if let nwg::EventData::OnWindowClose(close) = data {
                        close.close(false);
                    }
                    ui.window.set_visible(false);
                }
            }
            E::OnResize | E::OnWindowMaximize if h == ui.window.handle => self.fit_page(),
            E::OnContextMenu if h == ui.tray.handle => {
                let mut p = winapi::shared::windef::POINT { x: 0, y: 0 };
                unsafe { winapi::um::winuser::GetCursorPos(&mut p) };
                ui.menu.popup(p.x, p.y);
            }
            E::OnMousePress(nwg::MousePressEvent::MousePressLeftUp) if h == ui.tray.handle => self.show_window(),
            E::OnMenuItemSelected if h == ui.open.handle => self.show_window(),
            E::OnMenuItemSelected if h == ui.serve.handle => self.toggle_serving(),
            E::OnMenuItemSelected if h == ui.exit.handle => self.exit(),
            E::OnNotice if h == ui.notice.handle => self.drain(),
            E::OnTimerTick if h == ui.timer.handle => self.tick(),
            _ => {}
        }
    }

    fn after_open(&self, serve: bool) {
        if let Some(msg) = service::clear_stale_redirect(&self.state.borrow().settings) {
            amdbgen::term::warn(&msg);
        }
        if serve || self.state.borrow().settings.start_on_open {
            self.start_serving();
        }
        self.look();
        let shared = self.shared.clone();
        std::thread::spawn(move || keep_updated(shared));
    }

    fn shutdown(&self) {
        // Remove the tray icon and stop the map server, then leave the process at once. Tearing
        // the window and web view down by hand instead dispatches events into the closing window
        // -- nwg logged "RefCell already borrowed" (a re-entrant state borrow) and "Parent of
        // handler ... unbound" -- and a graceful WebView2 shutdown can even hang. Exiting drops
        // it all in one go; the OS releases the window, the web view and the single-instance
        // handles. This is the same clean exit the self-update already relies on.
        self.ui.tray.set_visibility(false);
        let running = self.state.borrow_mut().running.take();
        if let Some(r) = running {
            r.stop();
        }
        std::process::exit(0);
    }

    fn exit(&self) {
        self.state.borrow_mut().exiting = true;
        // Stop the 400 ms tick before anything is torn down: a tick firing into the window while
        // it closes is what nwg reported as "Parent of handler ... unbound".
        self.ui.timer.stop();
        self.ui.window.set_visible(false);
        nwg::stop_thread_dispatch();
    }

    fn show_window(&self) {
        let w = &self.ui.window;
        w.set_visible(true);
        w.restore();
        w.set_focus();
        if let Some(hwnd) = w.handle.hwnd() {
            unsafe { winapi::um::winuser::SetForegroundWindow(hwnd) };
        }
        self.fit_page();
    }

    fn tick(&self) {
        let (show, quit, push, scan) = {
            let st = self.state.borrow();
            let now = Instant::now();
            (st.instance.show_requested(), st.instance.quit_requested(), now >= st.next_push, now >= st.next_scan)
        };
        if quit {
            return self.exit();
        }
        if show {
            self.show_window();
        }
        if scan {
            self.scan_cache();
        }
        if push {
            self.push();
        }
    }

    /// Run a script on the page, or keep it until the page has loaded.
    fn script(&self, js: String) {
        let mut st = self.state.borrow_mut();
        if !st.page_ready {
            st.waiting.push(js);
        } else if let Some(p) = &st.page {
            let _ = p.evaluate_script(&js);
        }
    }

    fn say(&self, text: &str) {
        self.show_window();
        self.script(format!("app.say({})", json!(text)));
    }

    /// Everything the page shows, as it is now.
    fn push(&self) {
        let js = {
            let mut st = self.state.borrow_mut();
            st.next_push = Instant::now() + Duration::from_secs(3);
            if !st.page_ready {
                return;
            }
            let s = &st.settings;
            let sims = desktop::detect_sims();
            // Every library found, Steam's and the Xbox app's; a simulator without one as missing.
            let mut folders: Vec<Value> = Vec::new();
            for (i, v) in SimVersion::ALL.iter().enumerate() {
                let found: Vec<&Sim> = sims.iter().filter(|s| s.version == *v).collect();
                for s2 in &found {
                    folders.push(json!({"i":i,"name":s2.name,"path":s2.community.display().to_string(),"chosen":v.chosen(s).is_some()}));
                }
                if found.is_empty() {
                    folders.push(json!({"i":i,"name":v.label(),"path":null,"chosen":v.chosen(s).is_some()}));
                }
            }
            let state = json!({
                "phase": format!("{:?}", st.phase), "error": st.error, "version": APP_VERSION, "busy": st.busy,
                "loaded": st.running.as_ref().map_or(0, |r| r.airports_loaded()),
                "port": st.running.as_ref().map_or(amdbgen::bridge::DEFAULT_PORT, |r| r.http_port),
                "uptime": st.running.as_ref().map(|r| r.started.elapsed().as_secs()),
                "bytes": st.bytes, "planes": st.aircraft, "folders": folders,
                "opts": {"auto_update": s.auto_update, "start_on_open": s.start_on_open, "login": desktop::run_at_login(), "sim": desktop::start_with_sim(), "cache": s.cache, "folder": s.cache_dir.display().to_string(), "limit": s.limit_mb},
            });
            format!("app.state({state})")
        };
        self.script(js);
    }

    /// What other threads finished, and what was clicked on the page.
    fn drain(&self) {
        let lines = std::mem::take(&mut *self.shared.lines.lock().unwrap());
        if !lines.is_empty() {
            self.script(format!("app.log({})", json!(lines)));
        }
        if let Some(result) = self.shared.started.lock().unwrap().take() {
            let mut st = self.state.borrow_mut();
            match result {
                Ok(r) => {
                    st.running = Some(r);
                    st.phase = Phase::Serving;
                }
                Err(e) => {
                    st.phase = Phase::Failed;
                    st.error = format!("{e:#}");
                    amdbgen::term::error(&format!("Could not start: {e:#}"));
                }
            }
            drop(st);
            self.push();
            self.look();
        }
        if let Some(a) = self.shared.aircraft.lock().unwrap().take() {
            let mut st = self.state.borrow_mut();
            st.aircraft = a;
            st.busy = false;
            drop(st);
            self.push();
        }
        if let Some(b) = self.shared.cache_bytes.lock().unwrap().take() {
            self.state.borrow_mut().bytes = Some(b);
        }
        if let Some(setup) = self.shared.update.lock().unwrap().take() {
            let serving = matches!(self.state.borrow().phase, Phase::Serving | Phase::Starting);
            match setup.start(self.ui.window.visible(), serving) {
                Ok(()) => {
                    amdbgen::term::info(&format!("Updating to FX OANS {}", setup.version));
                    // Let go of this running .exe at once so the setup can replace it and open the
                    // new version. Leaving it to the setup to ask this copy to quit is not always
                    // enough: a slow shutdown keeps the file locked and the update rolls back.
                    std::process::exit(0);
                }
                Err(e) => amdbgen::term::warn(&format!("Update to {}: {e:#}", setup.version)),
            }
        }
        let said = std::mem::take(&mut *self.shared.say.lock().unwrap());
        for s in said {
            self.say(&s);
        }
        let commands = std::mem::take(&mut *self.shared.commands.lock().unwrap());
        for c in commands {
            if let Ok(v) = serde_json::from_str::<Value>(&c) {
                self.command(&v);
            }
        }
    }

    fn command(&self, v: &Value) {
        let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let on = v.get("on").and_then(Value::as_bool).unwrap_or(false);
        match text("c").as_str() {
            "ready" => {
                let waiting = {
                    let mut st = self.state.borrow_mut();
                    st.page_ready = true;
                    std::mem::take(&mut st.waiting)
                };
                self.push();
                waiting.into_iter().for_each(|js| self.script(js));
            }
            "serve" => self.toggle_serving(),
            "plane" => self.aircraft(text("id"), on),
            "opt" => self.option(&text("id"), on),
            "limit" => {
                self.state.borrow_mut().settings.limit_mb = v.get("mb").and_then(Value::as_u64).unwrap_or(0);
                self.save();
            }
            "folder" => {
                if let Some(dir) = self.pick_folder() {
                    self.state.borrow_mut().settings.cache_dir = dir;
                    self.save();
                    self.next_start();
                    self.scan_cache();
                }
            }
            "community" => {
                let Some(version) = v.get("i").and_then(Value::as_u64).and_then(|i| SimVersion::ALL.get(i as usize)).copied() else { return };
                let folder = if v.get("reset").is_some() {
                    None
                } else {
                    match self.pick_folder() {
                        Some(d) => Some(desktop::community_from_pick(&d)),
                        None => return,
                    }
                };
                version.set_chosen(&mut self.state.borrow_mut().settings, folder);
                self.save();
                self.look();
            }
            "airports" => {
                let dir = self.state.borrow().settings.airports_dir();
                let _ = std::fs::create_dir_all(&dir);
                desktop::reveal(&dir);
            }
            "savelog" => {
                let to = desktop::downloads_dir().join(format!("fx-oans-{}.log", chrono::Local::now().format("%Y%m%d-%H%M%S")));
                match std::fs::copy(log_path(), &to) {
                    Ok(_) => desktop::reveal_file(&to),
                    Err(e) => amdbgen::term::error(&format!("Could not save the log: {e}")),
                }
            }
            "report" => {
                amdbgen::term::info("Collecting aircraft information…");
                std::thread::spawn(|| match amdbgen::bridge::diagnostics::collect_to_downloads(None) {
                    Ok((report, _)) => {
                        amdbgen::term::success(&format!("Saved to Downloads: {}", report.file_name().unwrap_or_default().to_string_lossy()));
                        desktop::reveal_file(&report);
                    }
                    Err(e) => amdbgen::term::error(&format!("Could not write the aircraft report: {e:#}")),
                });
            }
            "buildlist" => self.build_from_list(),
            _ => {}
        }
        self.push();
    }

    fn pick_folder(&self) -> Option<PathBuf> {
        self.ui.folder.run(Some(&self.ui.window)).then(|| self.ui.folder.get_selected_item().ok()).flatten().map(PathBuf::from)
    }

    fn save(&self) {
        if let Err(e) = self.state.borrow().settings.save() {
            amdbgen::term::error(&format!("Could not save settings: {e:#}"));
        }
    }

    fn next_start(&self) {
        if self.state.borrow().phase == Phase::Serving {
            amdbgen::term::info("Storage changes apply the next time serving starts");
        }
    }

    fn toggle_serving(&self) {
        let phase = self.state.borrow().phase;
        match phase {
            Phase::Starting => return,
            Phase::Serving => {
                let running = self.state.borrow_mut().running.take();
                if let Some(r) = running {
                    r.stop();
                }
                self.state.borrow_mut().phase = Phase::Stopped;
                self.look();
            }
            Phase::Stopped | Phase::Failed => self.start_serving(),
        }
        self.push();
    }

    fn start_serving(&self) {
        let settings = {
            let mut st = self.state.borrow_mut();
            st.phase = Phase::Starting;
            st.error.clear();
            st.settings.clone()
        };
        self.push();
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let result = service::start(&settings, &service::Options::from_settings(&settings));
            *shared.started.lock().unwrap() = Some(result);
            shared.wake();
        });
    }

    fn look(&self) {
        let (settings, serving) = {
            let st = self.state.borrow();
            (st.settings.clone(), st.running.as_ref().is_some_and(|r| r.redirected))
        };
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            *shared.aircraft.lock().unwrap() = Some(look_at_aircraft(&settings, serving));
            shared.wake();
        });
    }

    fn scan_cache(&self) {
        let dir = {
            let mut st = self.state.borrow_mut();
            st.next_scan = Instant::now() + Duration::from_secs(60);
            st.settings.cache_dir.clone()
        };
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            *shared.cache_bytes.lock().unwrap() = Some(dir_size(&dir));
            shared.wake();
        });
    }

    fn aircraft(&self, id: String, on: bool) {
        match id.as_str() {
            "navigraph" => self.navigraph(on),
            _ => {
                let (settings, serving) = {
                    let mut st = self.state.borrow_mut();
                    st.busy = true;
                    (st.settings.clone(), st.running.as_ref().is_some_and(|r| r.redirected))
                };
                let shared = self.shared.clone();
                std::thread::spawn(move || {
                    if let Some(problem) = change_aircraft(&id, on) {
                        shared.say.lock().unwrap().push(problem);
                    }
                    *shared.aircraft.lock().unwrap() = Some(look_at_aircraft(&settings, serving));
                    shared.wake();
                });
            }
        }
    }

    /// The aircraft that ask Navigraph's address: pointed here while serving, which takes
    /// administrator rights both ways, so without them FX OANS opens again with them.
    fn navigraph(&self, on: bool) {
        let serving = self.state.borrow().phase == Phase::Serving;
        if on && !instance::is_elevated() {
            self.state.borrow_mut().settings.navigraph_redirect = true;
            self.save();
            if instance::run_elevated(if serving { "--relaunched --serve" } else { "--relaunched" }, false) {
                return self.exit();
            }
            self.state.borrow_mut().settings.navigraph_redirect = false;
            self.save();
            amdbgen::term::warn("Administrator permission was not given, so the option was not turned on");
        } else if setup_navigraph(on, false) == 0 {
            self.state.borrow_mut().settings.navigraph_redirect = on;
            self.save();
            if serving {
                // Restarted, so that the change applies now.
                self.toggle_serving();
                self.start_serving();
            }
        }
        self.look();
    }

    fn option(&self, id: &str, on: bool) {
        let exe = std::env::current_exe().unwrap_or_default();
        let result = match id {
            "login" => desktop::set_run_at_login(on, &exe),
            "sim" => desktop::set_start_with_sim(on, &exe).map(|_| ()),
            "start_on_open" | "cache" | "auto_update" => {
                let mut st = self.state.borrow_mut();
                if id == "cache" {
                    st.settings.cache = on;
                } else if id == "auto_update" {
                    st.settings.auto_update = on;
                } else {
                    st.settings.start_on_open = on;
                }
                drop(st);
                self.save();
                if id == "cache" {
                    self.next_start();
                }
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(e) = result {
            self.say(&format!("{e:#}"));
        }
    }

    /// Build every airport in a list file, in the background, skipping those already built.
    fn build_from_list(&self) {
        if LIST_BUILDING.load(Ordering::Relaxed) || !self.ui.list.run(Some(&self.ui.window)) {
            return;
        }
        let Ok(chosen) = self.ui.list.get_selected_item() else { return };
        let file = PathBuf::from(chosen);
        let settings = self.state.borrow().settings.clone();
        LIST_BUILDING.store(true, Ordering::Relaxed);
        amdbgen::term::info(&format!("Building the airports in {}", file.display()));
        std::thread::spawn(move || {
            match amdbgen::bridge::cli::build_list(&settings, &file) {
                Ok(n) => amdbgen::term::success(&format!("Done with the {n} airports in the list")),
                Err(e) => amdbgen::term::error(&format!("Could not build that list: {e:#}")),
            }
            LIST_BUILDING.store(false, Ordering::Relaxed);
        });
    }
}
