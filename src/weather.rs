//! Background Open-Meteo weather fetcher (no API key required) and forecast card renderer.

use crate::bangs::url_encode;
use crate::indexer::AppEntry;
use crate::theme::Palette;
use eframe::egui::{self, CornerRadius, RichText, Stroke};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct WeatherForecast {
    pub city: String,
    pub country: String,
    pub temp_c: f64,
    pub wind_kmh: f64,
    pub weather_code: i64,
    pub condition: String,
}

pub fn weather_code_label(code: i64) -> &'static str {
    match code {
        0 => "Clear sky",
        1 | 2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51..=57 => "Drizzle",
        61..=67 => "Rain",
        71..=77 => "Snow",
        80..=82 => "Rain showers",
        85 | 86 => "Snow showers",
        95..=99 => "Thunderstorm",
        _ => "Unknown",
    }
}

pub fn build_geocode_url(city: &str) -> String {
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json",
        url_encode(city.trim())
    )
}

pub fn build_forecast_url(lat: f64, lon: f64) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current_weather=true"
    )
}

pub fn parse_geocode_json(body: &Value) -> Option<(String, String, f64, f64)> {
    let first = body.get("results")?.as_array()?.first()?;
    let name = first.get("name")?.as_str()?.to_string();
    let country = first
        .get("country")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let lat = first.get("latitude")?.as_f64()?;
    let lon = first.get("longitude")?.as_f64()?;
    Some((name, country, lat, lon))
}

pub fn parse_forecast_json(city: String, country: String, body: &Value) -> Option<WeatherForecast> {
    let cw = body.get("current_weather")?;
    let temp_c = cw.get("temperature")?.as_f64()?;
    let wind_kmh = cw.get("windspeed").and_then(Value::as_f64).unwrap_or(0.0);
    let weather_code = cw.get("weathercode").and_then(Value::as_i64).unwrap_or(-1);
    Some(WeatherForecast {
        city,
        country,
        temp_c,
        wind_kmh,
        weather_code,
        condition: weather_code_label(weather_code).to_string(),
    })
}

pub fn fetch_weather(city: &str) -> Result<WeatherForecast, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(6))
        .build();

    let geo_url = build_geocode_url(city);
    let geo_json: Value = agent
        .get(&geo_url)
        .call()
        .map_err(|e| format!("Geocoding request failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Invalid geocoding response: {e}"))?;

    let (resolved_city, country, lat, lon) =
        parse_geocode_json(&geo_json).ok_or_else(|| format!("City not found: '{city}'"))?;

    let forecast_url = build_forecast_url(lat, lon);
    let forecast_json: Value = agent
        .get(&forecast_url)
        .call()
        .map_err(|e| format!("Forecast request failed: {e}"))?
        .into_json()
        .map_err(|e| format!("Invalid forecast response: {e}"))?;

    parse_forecast_json(resolved_city, country, &forecast_json)
        .ok_or_else(|| "Forecast data missing in Open-Meteo response".to_string())
}

pub fn spawn_weather_fetch<F>(city: String, cancel_gen: Arc<AtomicU64>, seq: u64, on_done: F)
where
    F: FnOnce(u64, Result<WeatherForecast, String>) + Send + 'static,
{
    std::thread::spawn(move || {
        let result = fetch_weather(&city);
        if cancel_gen.load(Ordering::Relaxed) == seq {
            on_done(seq, result);
        }
    });
}

/// Matches `weather <city>`.
pub fn match_weather_command(trimmed: &str) -> Option<Vec<AppEntry>> {
    let lower = trimmed.to_lowercase();
    if lower == "weather" {
        return Some(vec![AppEntry {
            id: "weather:prompt".to_string(),
            name: "Weather forecast...".to_string(),
            subtitle: "Type a city name after 'weather ' (Open-Meteo)".to_string(),
            launch_target: String::new(),
            entry_type: "weather".to_string(),
            icon_png: None,
        }]);
    }
    if lower.starts_with("weather ") {
        let city = trimmed[8..].trim();
        if city.is_empty() {
            return None;
        }
        return Some(vec![AppEntry {
            id: format!("weather:{}", city.to_lowercase()),
            name: format!("Weather in {city}"),
            subtitle: "Press Enter to fetch forecast via Open-Meteo".to_string(),
            launch_target: city.to_string(),
            entry_type: "weather".to_string(),
            icon_png: None,
        }]);
    }
    None
}

pub fn render_weather_card(
    ui: &mut egui::Ui,
    forecast: Option<&WeatherForecast>,
    loading: bool,
    error: Option<&str>,
    p: Palette,
) {
    ui.label(
        RichText::new("WEATHER FORECAST")
            .size(11.0)
            .color(p.section_header),
    );
    ui.add_space(10.0);

    if loading {
        ui.label(
            RichText::new("Fetching forecast from Open-Meteo...")
                .size(13.0)
                .color(p.text_muted),
        );
        return;
    }

    if let Some(err) = error {
        ui.label(RichText::new(err).size(12.5).color(p.danger));
        return;
    }

    let Some(w) = forecast else {
        ui.label(
            RichText::new("Type 'weather <city>' and press Enter")
                .size(12.5)
                .color(p.text_muted),
        );
        return;
    };

    egui::Frame::new()
        .fill(p.sel)
        .stroke(Stroke::new(1.0_f32, p.sel_border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            let location = if w.country.is_empty() {
                w.city.clone()
            } else {
                format!("{}, {}", w.city, w.country)
            };
            ui.label(RichText::new(location).size(16.0).color(p.text_primary));
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("{:.1}°C", w.temp_c))
                    .size(42.0)
                    .color(p.text_primary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("{} · WMO {}", w.condition, w.weather_code))
                    .size(13.0)
                    .color(p.text_muted),
            );
            ui.add_space(12.0);
            ui.label(
                RichText::new(format!("Wind: {:.1} km/h", w.wind_kmh))
                    .size(12.0)
                    .color(p.text_muted),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Source: Open-Meteo (no API key)")
                    .size(10.5)
                    .color(p.section_header),
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn builds_encoded_open_meteo_urls() {
        let geo = build_geocode_url("New York");
        assert!(geo.contains("name=New+York"));
        let fc = build_forecast_url(40.7128, -74.006);
        assert!(fc.contains("latitude=40.7128"));
        assert!(fc.contains("longitude=-74.0060"));
    }

    #[test]
    fn parses_geocode_and_forecast_payloads() {
        let geo = json!({
            "results": [{ "name": "Bengaluru", "country": "India", "latitude": 12.97, "longitude": 77.59 }]
        });
        let (city, country, lat, lon) = parse_geocode_json(&geo).expect("geocode result");
        assert_eq!(city, "Bengaluru");
        assert_eq!(country, "India");
        assert!((lat - 12.97).abs() < 1e-6);
        assert!((lon - 77.59).abs() < 1e-6);

        let fc = json!({
            "current_weather": { "temperature": 24.5, "windspeed": 11.2, "weathercode": 2 }
        });
        let parsed = parse_forecast_json(city, country, &fc).expect("forecast result");
        assert_eq!(parsed.condition, "Partly cloudy");
        assert!((parsed.temp_c - 24.5).abs() < 1e-6);
    }

    #[test]
    fn match_weather_command_parses_city() {
        assert!(match_weather_command("weather").is_some());
        let hits = match_weather_command("weather Tokyo").expect("weather hit");
        assert_eq!(hits[0].entry_type, "weather");
        assert_eq!(hits[0].launch_target, "Tokyo");
        assert!(match_weather_command("calc 1+1").is_none());
    }
}
