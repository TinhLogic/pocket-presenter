//! Thời tiết từ Open-Meteo. Hệ điều hành không mở dữ liệu của ứng dụng Thời tiết có sẵn cho app khác.

use super::location::{Located, Locator};
use crate::i18n::Lang;
use crate::settings::WeatherPlace;
use crate::types::{PlaceSource, WeatherSnapshot};
use reqwest::Client;
use serde::Deserialize;
use tokio::sync::Mutex;

const FRESH_FOR_MS: u64 = 20 * 60 * 1000;
const RETRY_AFTER_MS: u64 = 2 * 60 * 1000;
/// Đang đoán theo mạng thì hỏi lại vị trí thật sớm, để người dùng vừa cấp quyền là thấy đúng nơi.
const RELOCATE_AFTER_MS: u64 = 25 * 1000;
/// Bản cũ hơn mức này không còn ích gì nên ẩn đi thay vì hiện số liệu sai.
const DISCARD_AFTER_MS: u64 = 6 * 60 * 60 * 1000;

const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";
const GEOCODING_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";

const DEFAULT_LATITUDE: f64 = 10.8231;
const DEFAULT_LONGITUDE: f64 = 106.6297;

fn default_weather_place(lang: Lang) -> WeatherPlace {
    let name = match lang {
        Lang::Vi => "TP. Hồ Chí Minh",
        Lang::En => "Ho Chi Minh City",
    };
    WeatherPlace {
        name: name.to_string(),
        latitude: DEFAULT_LATITUDE,
        longitude: DEFAULT_LONGITUDE,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum FindPlaceError {
    NotFound,
    Offline,
}

#[derive(Default)]
struct Cache {
    snapshot: Option<WeatherSnapshot>,
    /// Lựa chọn của người dùng ứng với `snapshot`, đổi thành phố thì phải lấy lại ngay.
    chosen: Option<WeatherPlace>,
    next_fetch_at_ms: u64,
    next_locate_at_ms: u64,
}

impl Cache {
    fn should_relocate(&self, now_ms: u64) -> bool {
        let fallback = self
            .snapshot
            .as_ref()
            .is_some_and(|s| matches!(s.source, PlaceSource::Network | PlaceSource::Default));
        fallback && now_ms >= self.next_locate_at_ms
    }
}

pub struct WeatherModule {
    http: Client,
    locator: Locator,
    cache: Mutex<Cache>,
}

impl WeatherModule {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            locator: Locator::default(),
            cache: Mutex::new(Cache::default()),
        }
    }

    pub async fn snapshot(&self, now_ms: u64) -> Option<WeatherSnapshot> {
        let cache = self.cache.lock().await;
        cache
            .snapshot
            .clone()
            .filter(|s| now_ms.saturating_sub(s.fetched_at_ms) < DISCARD_AFTER_MS)
    }

    /// Lấy số liệu mới khi bản đang có đã cũ hoặc vừa đổi thành phố. Trả `true` nếu có thay đổi.
    pub async fn refresh(
        &self,
        chosen: Option<WeatherPlace>,
        lang: Lang,
        now_ms: u64,
    ) -> bool {
        let mut dropped_old_place = false;
        let due;
        {
            let mut cache = self.cache.lock().await;
            if cache.chosen != chosen {
                dropped_old_place = cache.snapshot.is_some();
                *cache = Cache {
                    chosen: chosen.clone(),
                    ..Cache::default()
                };
            }
            due = now_ms >= cache.next_fetch_at_ms;
            if !due && !cache.should_relocate(now_ms) {
                return false;
            }
            if due {
                cache.next_fetch_at_ms = now_ms + RETRY_AFTER_MS;
            }
            cache.next_locate_at_ms = now_ms + RELOCATE_AFTER_MS;
        }

        // Không giữ khóa trong lúc chờ mạng, để thiết bị mới vào vẫn đọc được bản cũ
        let spot = match chosen.clone() {
            Some(place) => Some((place, PlaceSource::Chosen)),
            None => match self.locator.locate(lang).await {
                Located::Found(place) => Some((place, PlaceSource::Device)),
                other => {
                    if other == Located::Unavailable {
                        self.cache.lock().await.next_locate_at_ms = now_ms + RETRY_AFTER_MS;
                    }
                    if !due {
                        return false;
                    }
                    Some((default_weather_place(lang), PlaceSource::Default))
                }
            },
        };
        let fetched = match spot {
            Some((place, source)) => self.fetch(place, source, now_ms).await,
            None => None,
        };

        let mut cache = self.cache.lock().await;
        if cache.chosen != chosen {
            return false;
        }
        match fetched {
            Some(snapshot) => {
                cache.snapshot = Some(snapshot);
                cache.next_fetch_at_ms = now_ms + FRESH_FOR_MS;
                true
            }
            None => dropped_old_place,
        }
    }

    async fn fetch(
        &self,
        place: WeatherPlace,
        source: PlaceSource,
        now_ms: u64,
    ) -> Option<WeatherSnapshot> {
        let forecast: Forecast = self
            .http
            .get(FORECAST_URL)
            .query(&[
                ("latitude", place.latitude.to_string()),
                ("longitude", place.longitude.to_string()),
                (
                    "current",
                    "temperature_2m,apparent_temperature,weather_code,is_day".to_string(),
                ),
                ("daily", "temperature_2m_max,temperature_2m_min".to_string()),
                ("timezone", "auto".to_string()),
                ("forecast_days", "1".to_string()),
            ])
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        forecast.into_snapshot(place.name, source, now_ms)
    }

    pub async fn find_place(&self, name: &str, lang: Lang) -> Result<WeatherPlace, FindPlaceError> {
        let found: GeocodingResponse = self
            .http
            .get(GEOCODING_URL)
            .query(&[("name", name), ("count", "1"), ("language", lang.as_str())])
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|_| FindPlaceError::Offline)?
            .json()
            .await
            .map_err(|_| FindPlaceError::Offline)?;
        found
            .results
            .into_iter()
            .next()
            .ok_or(FindPlaceError::NotFound)
    }
}

#[derive(Deserialize)]
struct Forecast {
    current: CurrentWeather,
    daily: DailyWeather,
}

#[derive(Deserialize)]
struct CurrentWeather {
    temperature_2m: f64,
    apparent_temperature: f64,
    weather_code: u16,
    is_day: u8,
}

#[derive(Deserialize)]
struct DailyWeather {
    temperature_2m_max: Vec<f64>,
    temperature_2m_min: Vec<f64>,
}

impl Forecast {
    fn into_snapshot(
        self,
        place: String,
        source: PlaceSource,
        now_ms: u64,
    ) -> Option<WeatherSnapshot> {
        Some(WeatherSnapshot {
            place,
            source,
            temperature: self.current.temperature_2m,
            apparent_temperature: self.current.apparent_temperature,
            high: *self.daily.temperature_2m_max.first()?,
            low: *self.daily.temperature_2m_min.first()?,
            code: self.current.weather_code,
            is_day: self.current.is_day != 0,
            fetched_at_ms: now_ms,
        })
    }
}

/// Không có kết quả thì Open-Meteo bỏ hẳn trường `results`.
#[derive(Deserialize)]
struct GeocodingResponse {
    #[serde(default)]
    results: Vec<WeatherPlace>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_forecast_and_place_responses() {
        let forecast: Forecast = serde_json::from_str(
            r#"{"latitude":21.05,"timezone":"Asia/Bangkok",
                "current":{"time":"2026-12-31T16:45","interval":900,"temperature_2m":21.5,"apparent_temperature":20.9,"weather_code":61,"is_day":0},
                "daily":{"time":["2026-12-31"],"temperature_2m_max":[23.9],"temperature_2m_min":[16.0]}}"#,
        )
        .unwrap();
        let snap = forecast
            .into_snapshot("Hà Nội".to_string(), PlaceSource::Device, 42)
            .unwrap();
        assert_eq!((snap.temperature, snap.apparent_temperature), (21.5, 20.9));
        assert_eq!((snap.high, snap.low), (23.9, 16.0));
        assert_eq!((snap.code, snap.is_day, snap.fetched_at_ms), (61, false, 42));

        let found: GeocodingResponse = serde_json::from_str(
            r#"{"results":[{"id":1583992,"name":"Đà Nẵng","latitude":16.06778,"longitude":108.22083,"country":"Việt Nam"}]}"#,
        )
        .unwrap();
        assert_eq!(found.results[0].name, "Đà Nẵng");
        let missing: GeocodingResponse = serde_json::from_str(r#"{"generationtime_ms":0.5}"#).unwrap();
        assert!(missing.results.is_empty());

        let vi_default = default_weather_place(Lang::Vi);
        assert_eq!(vi_default.name, "TP. Hồ Chí Minh");
        let en_default = default_weather_place(Lang::En);
        assert_eq!(en_default.name, "Ho Chi Minh City");
    }
}
