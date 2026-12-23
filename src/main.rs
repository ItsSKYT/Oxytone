#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod audio;
mod backend;
mod collection;
mod connect;
mod core;
mod demo;
mod discord;
mod dj;
mod i18n;
mod icons;
mod input;
mod internal;
mod local;
mod lrclib;
mod mediakeys;
mod model;
mod platform;
mod playplay;
mod proto;
mod single;
mod soloist;
mod stats;
mod theme;
mod ui;

use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

fn main() {
    // Linux: some Wayland compositors (e.g. WSLg's) lack protocol versions GPUI needs and make
    // it panic at start. Fall back to X11 (XWayland) under WSL or when OXYTONE_X11=1 is set.
    // Done first, before any other thread exists, so changing the environment is sound.
    #[cfg(target_os = "linux")]
    {
        let wsl = std::env::var_os("WSL_DISTRO_NAME").is_some()
            || std::fs::read_to_string("/proc/version").is_ok_and(|v| v.to_lowercase().contains("microsoft"));
        if wsl || std::env::var_os("OXYTONE_X11").is_some() {
            unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
        }
    }

    // Headless audio decrypt: `oxytone --decrypt <spotify:track:…> [output]`.
    // Needs no window, but must not share the rotating refresh token with the
    // GUI: refuse while another Oxytone is running.
    let args: Vec<String> = std::env::args().collect();
    let decrypt_args = args
        .iter()
        .position(|a| a == "--decrypt")
        .map(|pos| (args.get(pos + 1).cloned(), args.get(pos + 2).map(std::path::PathBuf::from)));
    if decrypt_args.is_some() && !single::acquire_single_instance() {
        eprintln!("Oxytone is already running; close it before using --decrypt");
        std::process::exit(1);
    }
    if let Some((uri, output)) = decrypt_args {
        let Some(uri) = uri else {
            eprintln!("usage: oxytone --decrypt <spotify:track:URI> [output-file]");
            std::process::exit(2);
        };
        let _ = env_logger::Builder::from_env(
            env_logger::Env::default().default_filter_or("oxytone=debug"),
        )
        .try_init();
        let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt,
            Err(e) => {
                eprintln!("runtime: {e}");
                std::process::exit(1);
            }
        };
        match rt.block_on(audio::decrypt_track_to_file(&uri, output)) {
            Ok(path) => {
                println!("{}", path.display());
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("decrypt failed: {e:#}");
                std::process::exit(1);
            }
        }
    }

    // A second Oxytone would fight over Soloist's data dir; focus the running one instead.
    // The demo touches neither, so it may run next to it.
    if !platform::demo() && !single::acquire_single_instance() {
        return;
    }

    platform::migrate_settings();
    let log_dir = crate::platform::data_dir();
    let _ = std::fs::create_dir_all(&log_dir);
    let mut logger = env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("oxytone=debug,librespot=info"),
    );
    if let Ok(f) = std::fs::File::create(log_dir.join("oxytone.log")) {
        logger.target(env_logger::Target::Pipe(Box::new(f)));
    }
    logger.init();

    // Language: saved choice → Windows UI language → English.
    let saved_lang = std::fs::read(log_dir.join("settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("language").and_then(|l| l.as_str()).and_then(i18n::Lang::from_code));
    i18n::set(saved_lang.unwrap_or_else(i18n::detect));
    log::info!("Oxytone {} starting", env!("CARGO_PKG_VERSION"));

    let (ev_tx, ev_rx) = futures::channel::mpsc::unbounded();
    let cmd_tx = backend::spawn(ev_tx);
    mediakeys::spawn(cmd_tx.clone());

    Application::new().with_assets(icons::Assets).run(move |cx: &mut App| {
        let fonts = [
            &include_bytes!("../assets/fonts/Onest-Regular.ttf")[..],
            &include_bytes!("../assets/fonts/Onest-SemiBold.ttf")[..],
            &include_bytes!("../assets/fonts/Onest-Bold.ttf")[..],
            &include_bytes!("../assets/fonts/BricolageGrotesque-Bold.ttf")[..],
        ];
        if let Err(e) = cx.text_system().add_fonts(fonts.map(std::borrow::Cow::Borrowed).to_vec()) {
            log::warn!("fonts: {e}");
        }
        input::bind_keys(cx);
        ui::bind_keys(cx);

        let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
        // Restore the last window placement (if it still looks sane).
        let saved_window = std::fs::read(crate::platform::data_dir().join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| serde_json::from_value::<([f32; 4], bool)>(v.get("window")?.clone()).ok())
            .filter(|(r, _)| r[2] >= 900. && r[3] >= 560. && r[0] > -2000. && r[1] > -200.);
        let window_bounds = match saved_window {
            Some((r, maximized)) => {
                let b = Bounds::new(gpui::point(px(r[0]), px(r[1])), size(px(r[2]), px(r[3])));
                if maximized { WindowBounds::Maximized(b) } else { WindowBounds::Windowed(b) }
            }
            None => WindowBounds::Windowed(bounds),
        };
        let mut ev_rx = Some(ev_rx);
        let main_window = cx.open_window(
            WindowOptions {
                window_bounds: Some(window_bounds),
                window_min_size: Some(size(px(900.), px(560.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Oxytone".into()),
                    ..Default::default()
                }),
                app_id: Some("oxytone".into()),
                ..Default::default()
            },
            move |window, cx| {
                let rx = ev_rx.take().expect("window opened once");
                cx.new(|cx| ui::Oxytone::new(cmd_tx.clone(), rx, window, cx))
            },
        )
        .expect("open window");
        let main_id = main_window.window_id();
        // The mini player does not keep the app running on its own.
        cx.on_window_closed(move |cx| {
            if !cx.windows().iter().any(|w| w.window_id() == main_id) {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
