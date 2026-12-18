//! meteo-kindle: a stand-alone weather display for a jailbroken Kindle 4.

mod clock;
mod config;
mod csvlog;
mod draw;
mod forecast;
mod icons;
mod pages;
mod schedule;
mod time;

use std::path::Path;

const USAGE: &str = "usage: meteo-kindle render --fake FIXTURE.json NOW_UNIX [OUT_DIR]";

fn render_fake(fixture: &str, now: i64, out: &Path) -> Result<(), String> {
    let body = std::fs::read_to_string(fixture).map_err(|e| format!("{fixture}: {e}"))?;
    let w = forecast::parse(&body, now)?;
    let f = draw::Fonts::load();
    let cfg = config::Config::default();
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let st = |offline| pages::Status {
        now,
        battery: Some(96),
        offline,
        place: cfg.place.clone(),
    };
    let stale = forecast::Weather {
        fetched_at: now - 5 * 3600,
        ..w.clone()
    };
    let empty = forecast::Weather::default();
    let shots: [(&str, usize, &forecast::Weather, bool); 5] = [
        ("1-now", 0, &w, false),
        ("2-next24h", 1, &w, false),
        ("3-days", 2, &w, false),
        ("4-now-offline", 0, &stale, true),
        ("5-now-nodata", 0, &empty, true),
    ];
    for (name, page, weather, offline) in shots {
        let png = pages::render(page, weather, &st(offline), &f).to_png(cfg.usable_height);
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
        _ => Err(USAGE.into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
