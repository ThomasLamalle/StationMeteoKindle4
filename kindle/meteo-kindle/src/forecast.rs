//! Weather model, the `Forecast` trait and the Open-Meteo client.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Now {
    pub temp: Option<f32>,
    pub feels_like: Option<f32>,
    pub humidity: Option<f32>,
    pub wind_kmh: Option<f32>,
    pub wind_dir: Option<f32>,
    pub gusts: Option<f32>,
    pub code: Option<u8>,
    pub is_day: bool,
    pub rain_next_hour: Option<f32>,
    /// Sea surface temperature at the configured sea point (Marine API).
    pub sea_temp: Option<f32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Hour {
    pub ts: i64,
    pub temp: Option<f32>,
    pub precip_mm: Option<f32>,
    pub precip_prob: Option<f32>,
    pub code: Option<u8>,
    pub wind_kmh: Option<f32>,
    pub wind_dir: Option<f32>,
    pub gusts: Option<f32>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Day {
    /// Local midnight, as Unix seconds.
    pub date: i64,
    pub tmin: Option<f32>,
    pub tmax: Option<f32>,
    pub precip_mm: Option<f32>,
    pub code: Option<u8>,
    pub sunrise: Option<i64>,
    pub sunset: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Weather {
    /// 0 = never fetched.
    pub fetched_at: i64,
    pub utc_offset: i32,
    pub now: Now,
    pub hourly: Vec<Hour>,
    pub daily: Vec<Day>,
}

impl Weather {
    /// The day containing `ts`, if the forecast covers it.
    pub fn day_of(&self, ts: i64) -> Option<&Day> {
        self.daily
            .iter()
            .find(|d| ts >= d.date && ts < d.date + 86_400)
    }

    pub fn is_day_at(&self, ts: i64) -> bool {
        match self.day_of(ts).and_then(|d| Some((d.sunrise?, d.sunset?))) {
            Some((rise, set)) => ts >= rise && ts < set,
            None => (7..19).contains(&crate::time::local(ts, self.utc_offset).hour),
        }
    }
}

pub trait Forecast {
    fn fetch(&self, now: i64) -> Result<Weather, String>;
}

pub struct OpenMeteo {
    pub base_url: String,
    pub marine_url: String,
    pub sea_lat: f64,
    pub sea_lon: f64,
    pub lat: f64,
    pub lon: f64,
    pub timezone: String,
    pub timeout: Duration,
}

impl OpenMeteo {
    pub fn url(&self) -> String {
        format!(
            "{}/v1/forecast?latitude={}&longitude={}\
             &current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,wind_direction_10m,wind_gusts_10m,weather_code,is_day\
             &minutely_15=precipitation&forecast_minutely_15=4\
             &hourly=temperature_2m,precipitation,precipitation_probability,weather_code,wind_speed_10m,wind_direction_10m,wind_gusts_10m\
             &daily=temperature_2m_min,temperature_2m_max,precipitation_sum,weather_code,sunrise,sunset\
             &timezone={}&timeformat=unixtime&forecast_days=7&wind_speed_unit=kmh",
            self.base_url.trim_end_matches('/'),
            self.lat,
            self.lon,
            self.timezone.replace('/', "%2F")
        )
    }
}

impl OpenMeteo {
    pub fn marine_url(&self) -> String {
        format!(
            "{}/v1/marine?latitude={}&longitude={}&current=sea_surface_temperature&timezone={}&timeformat=unixtime",
            self.marine_url.trim_end_matches('/'),
            self.sea_lat,
            self.sea_lon,
            self.timezone.replace('/', "%2F")
        )
    }

    fn fetch_sea(&self, agent: &ureq::Agent) -> Option<f32> {
        let body = agent
            .get(&self.marine_url())
            .call()
            .ok()?
            .into_string()
            .ok()?;
        parse_sea(&body)
    }
}

/// Sea surface temperature from a Marine API answer; `None` if absent or null.
pub fn parse_sea(body: &str) -> Option<f32> {
    let v: Value = serde_json::from_str(body).ok()?;
    num(v.get("current")?.get("sea_surface_temperature"))
}

impl Forecast for OpenMeteo {
    fn fetch(&self, now: i64) -> Result<Weather, String> {
        let agent = ureq::AgentBuilder::new().timeout(self.timeout).build();
        let resp = agent
            .get(&self.url())
            .call()
            .map_err(|e| format!("http: {e}"))?;
        let body = resp.into_string().map_err(|e| format!("read: {e}"))?;
        let mut w = parse(&body, now)?;
        // The sea temperature is optional: a Marine API failure must not fail the refresh.
        w.now.sea_temp = self.fetch_sea(&agent);
        Ok(w)
    }
}

fn num(v: Option<&Value>) -> Option<f32> {
    v?.as_f64().map(|x| x as f32)
}

fn code(v: Option<&Value>) -> Option<u8> {
    v?.as_u64().and_then(|x| u8::try_from(x).ok())
}

fn arr<'a>(v: &'a Value, section: &str, key: &str) -> &'a [Value] {
    v.get(section)
        .and_then(|s| s.get(key))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// Parses an Open-Meteo answer (`timeformat=unixtime`). Missing or null values become `None`.
pub fn parse(body: &str, fetched_at: i64) -> Result<Weather, String> {
    let v: Value = serde_json::from_str(body).map_err(|e| format!("json: {e}"))?;
    if !v.is_object() {
        return Err("json: not an object".into());
    }
    if v.get("error").and_then(Value::as_bool) == Some(true) {
        return Err(format!(
            "api: {}",
            v.get("reason").and_then(Value::as_str).unwrap_or("error")
        ));
    }
    let cur = v.get("current").unwrap_or(&Value::Null);
    let rain: Vec<f32> = arr(&v, "minutely_15", "precipitation")
        .iter()
        .filter_map(Value::as_f64)
        .map(|x| x as f32)
        .collect();
    let now = Now {
        temp: num(cur.get("temperature_2m")),
        feels_like: num(cur.get("apparent_temperature")),
        humidity: num(cur.get("relative_humidity_2m")),
        wind_kmh: num(cur.get("wind_speed_10m")),
        wind_dir: num(cur.get("wind_direction_10m")),
        gusts: num(cur.get("wind_gusts_10m")),
        code: code(cur.get("weather_code")),
        is_day: cur.get("is_day").and_then(Value::as_i64) != Some(0),
        rain_next_hour: if rain.is_empty() {
            None
        } else {
            Some(rain.iter().sum())
        },
        sea_temp: None,
    };

    let (hws, hwd, hwg) = (
        arr(&v, "hourly", "wind_speed_10m"),
        arr(&v, "hourly", "wind_direction_10m"),
        arr(&v, "hourly", "wind_gusts_10m"),
    );
    let (ht, htemp, hrain, hprob, hcode) = (
        arr(&v, "hourly", "time"),
        arr(&v, "hourly", "temperature_2m"),
        arr(&v, "hourly", "precipitation"),
        arr(&v, "hourly", "precipitation_probability"),
        arr(&v, "hourly", "weather_code"),
    );
    let hourly = ht
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            Some(Hour {
                ts: t.as_i64()?,
                temp: num(htemp.get(i)),
                precip_mm: num(hrain.get(i)),
                precip_prob: num(hprob.get(i)),
                code: code(hcode.get(i)),
                wind_kmh: num(hws.get(i)),
                wind_dir: num(hwd.get(i)),
                gusts: num(hwg.get(i)),
            })
        })
        .collect();

    let (dt, dmin, dmax, drain, dcode, drise, dset) = (
        arr(&v, "daily", "time"),
        arr(&v, "daily", "temperature_2m_min"),
        arr(&v, "daily", "temperature_2m_max"),
        arr(&v, "daily", "precipitation_sum"),
        arr(&v, "daily", "weather_code"),
        arr(&v, "daily", "sunrise"),
        arr(&v, "daily", "sunset"),
    );
    let daily = dt
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            Some(Day {
                date: t.as_i64()?,
                tmin: num(dmin.get(i)),
                tmax: num(dmax.get(i)),
                precip_mm: num(drain.get(i)),
                code: code(dcode.get(i)),
                sunrise: drise.get(i).and_then(Value::as_i64),
                sunset: dset.get(i).and_then(Value::as_i64),
            })
        })
        .collect();

    let utc_offset = v
        .get("utc_offset_seconds")
        .and_then(Value::as_i64)
        .unwrap_or(0) as i32;
    Ok(Weather {
        fetched_at,
        utc_offset,
        now,
        hourly,
        daily,
    })
}

pub fn load_cache(path: &Path) -> Option<Weather> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub fn save_cache(path: &Path, w: &Weather) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(w).map_err(std::io::Error::other)?)?;
    std::fs::rename(tmp, path)
}

/// Fetches and, only on success, replaces the cache.
pub fn refresh(src: &dyn Forecast, cache: &Path, now: i64) -> Result<Weather, String> {
    let w = src.fetch(now)?;
    save_cache(cache, &w).map_err(|e| format!("cache: {e}"))?;
    Ok(w)
}

#[cfg(test)]
pub const FIXTURE: &str = include_str!("../tests/fixtures/locmiquelic.json");
#[cfg(test)]
pub const FIXTURE_NOW: i64 = 1797627900;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn parses_real_answer() {
        let w = parse(FIXTURE, FIXTURE_NOW).unwrap();
        assert_eq!(w.utc_offset, 3600);
        assert!(w.hourly.len() >= 7 * 24, "{} hours", w.hourly.len());
        assert_eq!(w.daily.len(), 7);
        assert!(w.now.temp.is_some() && w.now.humidity.is_some() && w.now.code.is_some());
        assert!(w.now.rain_next_hour.is_some());
        assert!(w
            .daily
            .iter()
            .all(|d| d.sunrise.is_some() && d.tmin <= d.tmax));
        assert!(w.day_of(FIXTURE_NOW).is_some());
    }

    #[test]
    fn nulls_and_missing_fields_are_none() {
        let body = r#"{"current":{"temperature_2m":null},"hourly":{"time":[1797620400,null],"temperature_2m":[null]},"daily":{"time":[1797548400]}}"#;
        let w = parse(body, 5).unwrap();
        assert_eq!(
            w.now,
            Now {
                is_day: true,
                ..Now::default()
            }
        );
        assert_eq!(
            w.hourly,
            vec![Hour {
                ts: 1_797_620_400,
                ..Hour::default()
            }]
        );
        assert_eq!(w.daily[0].tmax, None);
        assert!(parse("{}", 5).unwrap().hourly.is_empty());
    }

    #[test]
    fn garbage_and_api_errors_fail() {
        assert!(parse("<html>502</html>", 5).is_err());
        assert!(parse("[1,2]", 5).is_err());
        assert_eq!(
            parse(r#"{"error":true,"reason":"bad lat"}"#, 5).unwrap_err(),
            "api: bad lat"
        );
    }

    /// A one-shot local HTTP server; `None` = accept and never answer.
    fn server(answer: Option<&'static str>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf);
                match answer {
                    Some(a) => drop(s.write_all(a.as_bytes())),
                    None => std::thread::sleep(Duration::from_secs(3)),
                }
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    fn client(base_url: String) -> OpenMeteo {
        OpenMeteo {
            base_url,
            marine_url: "http://127.0.0.1:9".into(),
            sea_lat: 47.7,
            sea_lon: -3.35,
            lat: 47.7,
            lon: -3.3,
            timezone: "Europe/Paris".into(),
            timeout: Duration::from_millis(500),
        }
    }

    fn temp_cache(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("meteo-{name}-{}.json", std::process::id()));
        save_cache(
            &p,
            &Weather {
                fetched_at: 42,
                ..Weather::default()
            },
        )
        .unwrap();
        p
    }

    #[test]
    fn http_500_and_timeout_keep_cache() {
        for (name, answer) in [
            (
                "500",
                Some("HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n"),
            ),
            ("timeout", None),
        ] {
            let cache = temp_cache(name);
            assert!(
                refresh(&client(server(answer)), &cache, 99).is_err(),
                "{name}"
            );
            assert_eq!(load_cache(&cache).unwrap().fetched_at, 42, "{name}");
            std::fs::remove_file(cache).unwrap();
        }
    }

    #[test]
    fn success_replaces_cache() {
        let body: &'static str = Box::leak(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{FIXTURE}", FIXTURE.len()).into_boxed_str());
        let cache = temp_cache("ok");
        let w = refresh(&client(server(Some(body))), &cache, 99).unwrap();
        assert_eq!(load_cache(&cache).unwrap(), w);
        assert_eq!(w.fetched_at, 99);
        std::fs::remove_file(cache).unwrap();
    }

    #[test]
    fn sea_temperature() {
        let ok = r#"{"current":{"time":1,"sea_surface_temperature":12.4}}"#;
        assert_eq!(parse_sea(ok), Some(12.4));
        assert_eq!(
            parse_sea(r#"{"current":{"sea_surface_temperature":null}}"#),
            None
        );
        assert_eq!(parse_sea("{}"), None);
        assert_eq!(parse_sea("<html>"), None);
        let u = client("x".into()).marine_url();
        assert!(
            u.contains("/v1/marine?latitude=47.7&longitude=-3.35&current=sea_surface_temperature"),
            "{u}"
        );
    }

    #[test]
    fn url_has_location_and_timezone() {
        let u = client("https://api.open-meteo.com/".into()).url();
        assert!(
            u.starts_with(
                "https://api.open-meteo.com/v1/forecast?latitude=47.7&longitude=-3.3&current="
            ),
            "{u}"
        );
        assert!(u.contains("&timezone=Europe%2FParis&timeformat=unixtime&forecast_days=7"));
        assert!(!u.contains(' '));
    }
}
