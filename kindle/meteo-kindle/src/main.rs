//! meteo-kindle: a stand-alone weather display for a jailbroken Kindle 4.

mod app;
mod clock;
mod config;
mod csvlog;
mod device;
mod draw;
mod forecast;
mod icons;
mod pages;
mod schedule;
mod time;

use std::path::Path;

const USAGE: &str =
    "usage: meteo-kindle run [CONFIG.toml] | render --fake FIXTURE.json NOW_UNIX [OUT_DIR]";
const CONFIG: &str = "/mnt/us/meteo/config.toml";

fn run(config_path: &str) -> Result<(), String> {
    let (cfg, cfg_err) = match config::Config::load(Path::new(config_path)) {
        Ok(c) => (c, None),
        Err(e) => (config::Config::default(), Some(e)),
    };
    let _ = std::fs::create_dir_all(&cfg.data_dir);
    let log = device::Logger::new(Path::new(&cfg.data_dir).join("meteo-log.txt"));
    log.line(&format!("start meteo-kindle {}", env!("CARGO_PKG_VERSION")));
    let panic_log = Path::new(&cfg.data_dir).join("meteo-log.txt");
    std::panic::set_hook(Box::new(move |info| {
        device::Logger::new(panic_log.clone()).line(&format!("PANIC {info}"))
    }));
    if let Some(e) = &cfg_err {
        log.line(e);
        device::show_text(30, e);
        std::thread::sleep(std::time::Duration::from_secs(10));
    }
    app::App::new(cfg, log).run();
    Ok(())
}

fn render_fake(fixture: &str, now: i64, out: &Path) -> Result<(), String> {
    let body = std::fs::read_to_string(fixture).map_err(|e| format!("{fixture}: {e}"))?;
    let mut w = forecast::parse(&body, now)?;
    // The fixture is a forecast answer only: fake a sea temperature for the preview.
    w.now.sea_temp = Some(12.4);
    let f = draw::Fonts::load();
    let cfg = config::Config::default();
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let st = |offline, asleep| pages::Status {
        now,
        battery: Some(96),
        offline,
        place: cfg.place.clone(),
        busy: false,
        asleep,
    };
    let stale = forecast::Weather {
        fetched_at: now - 5 * 3600,
        ..w.clone()
    };
    let empty = forecast::Weather::default();
    let shots: [(&str, usize, &forecast::Weather, bool, bool); 7] = [
        ("1-now", 0, &w, false, false),
        ("2-next24h", 1, &w, false, false),
        ("3-days", 2, &w, false, false),
        ("4-now-offline", 0, &stale, true, false),
        ("5-now-nodata", 0, &empty, true, false),
        ("6-now-asleep", 0, &w, false, true),
        ("7-now-offline-asleep", 0, &stale, true, true),
    ];
    for (name, page, weather, offline, asleep) in shots {
        let png = pages::render(page, weather, &st(offline, asleep), &f).to_png(cfg.usable_height);
        std::fs::write(out.join(format!("{name}.png")), png).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [_, "render", "--fake", fixture, now, rest @ ..] => match now.parse() {
            Ok(now) => render_fake(
                fixture,
                now,
                Path::new(rest.first().copied().unwrap_or(".")),
            ),
            Err(_) => Err(USAGE.into()),
        },
        [_, "run"] => run(CONFIG),
        [_, "run", path] => run(path),
        _ => Err(USAGE.into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
