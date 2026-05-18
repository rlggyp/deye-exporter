use crate::Error;
use crate::config;

use std::collections::HashMap;
use std::str::FromStr;

use chrono::Datelike;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Debug)]
pub struct Client {
    http_client: reqwest::Client,
}

impl Client {
    pub async fn new(config: &config::Config) -> Result<Self, Error> {
        let auth_value = format!("Bearer {}", config.access_token);
        let auth_vlaue = match reqwest::header::HeaderValue::from_str(&auth_value) {
            Ok(v) => v,
            Err(e) => {
                log::error!("{e}");
                let e = format!("{e}");
                return Err(e.into());
            },
        };

        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::AUTHORIZATION, auth_vlaue);

        let http_client = reqwest::ClientBuilder::new()
            .default_headers(headers)
            .timeout(std::time::Duration::from_secs(10))
            .build()?;

        Ok(Client { http_client })
    }

    pub async fn get_operating(&self, station_id: &str) -> Result<EnergyFlow, Error> {
        let url = format!("https://www.deyecloud.com/maintain-s/operating/system/{}", station_id);
        log::debug!("url: {}", url);

        let mut data = self.http_client.get(url) 
            .send()
            .await
            .map_err(|e| {
                log::error!("{e}");
                e
            })?
            .json::<EnergyFlow>()
            .await
            .map_err(|e| {
                log::error!("{e}");
                e
            })?;

        data.normalize();
        Ok(data)
    }

    pub async fn get_weather(&self, station_id: &str) -> Result<WeatherItem, Error> {
        let url = format!("https://www.deyecloud.com/weather-s/weather/station/get?stationId={}", station_id);
        log::debug!("url: {}", url);

        let data = self.http_client.get(url) 
            .send()
            .await
            .map_err(|e| {
                log::error!("{e}");
                e
            })?
            .json::<WeatherData>()
            .await
            .map_err(|e| {
                log::error!("{e}");
                e
            })?;

        let data = data.weather_list.first().cloned().unwrap_or(WeatherItem { temperature: 0.0, humidity: 0.0 });
        Ok(data)
    }

    pub async fn get_production_and_consumption(&self, station_id: &str) -> Result<ProductionAndConsumption, Error> {
        let now =  chrono::Utc::now();
        let month = now.month();
        let year = now.year();

        let queries: HashMap<&str, String> = HashMap::from_iter([
            ("year", format!("{}", year)),
            ("month", format!("{}", month)),
        ]);

        let queries = queries
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<String>>();

        let url = &format!("https://www.deyecloud.com/maintain-s/history/power/analysis/{station_id}/month");
        let mut url = reqwest::Url::from_str(url)?;
        url.set_query(Some(&queries.join("&")));

        log::debug!("url : {}", url.as_str());

        let mut data = self.http_client.get(url) 
            .send()
            .await
            .map_err(|e| {
                log::error!("{e}");
                e
            })?
            .json::<ProductionAndConsumption>()
            .await
            .map_err(|e| {
                log::error!("{e}");
                e
            })?;

        data.normalize();

        Ok(data)
    }

    pub async fn get_station(&self, station_id: &str) -> Result<Station, Error> {
        let url = &format!("https://www.deyecloud.com/maintain-s/station/{station_id}");

        log::debug!("url : {}", url.as_str());

        let data = self.http_client.get(url) 
            .send()
            .await
            .map_err(|e| {
                log::error!("{e}");
                e
            })?
            .json::<Station>()
            .await
            .map_err(|e| {
                log::error!("{e}");
                e
            })?;

        Ok(data)
    }
}

fn string_or_number<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let v = Value::deserialize(deserializer)?;
    match v {
        Value::String(s) => Ok(s),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(serde::de::Error::custom("expected string or number")),
    }
}

fn f32_from_string_or_number<'de, D>(deserializer: D) -> Result<f32, D::Error>
where
    D: Deserializer<'de>,
{
    let v = Value::deserialize(deserializer)?;
    match v {
        Value::Null => Ok(0.0),
        Value::Number(n) => n.as_f64().map(|x| x as f32).ok_or_else(|| serde::de::Error::custom("invalid number")),
        Value::String(s) => s
            .parse::<f32>()
            .map_err(|_| serde::de::Error::custom("invalid float string")),
        _ => Err(serde::de::Error::custom("expected string or number")),
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct EnergyFlow {
    #[serde(rename = "batterySoc", deserialize_with = "f32_from_string_or_number")]
    pub battery_soc_ratio: f32,

    #[serde(rename = "batteryPower", deserialize_with = "f32_from_string_or_number")]
    pub battery_discharge: f32,

    #[serde(rename = "usePower", deserialize_with = "f32_from_string_or_number")]
    pub load_power: f32,

    #[serde(rename = "wirePower", deserialize_with = "f32_from_string_or_number")]
    pub grid_import: f32,

    #[serde(rename = "generationPower", deserialize_with = "f32_from_string_or_number")]
    pub solar_generation: f32,

    #[serde(rename = "generationValue", deserialize_with = "f32_from_string_or_number")]
    pub solar_generation_daily: f32,

    #[serde(rename = "networkStatus", deserialize_with = "string_or_number")]
    pub network_status: String,
}

impl EnergyFlow {
    pub fn normalize(&mut self) {
        self.battery_soc_ratio = self.battery_soc_ratio / 100.0;
        self.solar_generation_daily = self.solar_generation_daily * 1000.0;

        self.network_status = match self.network_status.as_str() {
            "NORMAL" => 0.to_string(),
            "PARTIAL_OFFLINE" => 1.to_string(),
            "ALL_OFFLINE" => 2.to_string(),
            "NO_DEVICE" => 3.to_string(),
            _ => 4.to_string(),
        };
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherData {
    weather_list: Vec<WeatherItem>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WeatherItem {
    #[serde(rename = "temp", deserialize_with = "f32_from_string_or_number")]
    pub temperature: f32,

    #[serde(deserialize_with = "f32_from_string_or_number")]
    pub humidity: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Station {
    #[serde(rename = "installedCapacity", deserialize_with = "string_or_number")]
    pub installed_capacity: String,
}

#[derive(Debug, serde::Deserialize)]
pub struct ProductionAndConsumption {
    #[serde(rename = "uvFromBuy", deserialize_with = "f32_from_string_or_number")]
    pub monthly_grid: f32, // div 100
    #[serde(rename = "uvFromBuyRatio", deserialize_with = "f32_from_string_or_number")]
    pub monthly_grid_ratio: f32, // round

    #[serde(rename = "uvFromGen", deserialize_with = "f32_from_string_or_number")]
    pub monthly_solar_usage: f32, // div 100
    #[serde(rename = "uvFromGenRatio", deserialize_with = "f32_from_string_or_number")]
    pub monthly_solar_usage_ratio: f32, // round

    #[serde(rename = "uvFromDischarge", deserialize_with = "f32_from_string_or_number")]
    pub monthly_battery_discharge: f32, // div 100
    #[serde(rename = "uvFromDischargeRatio", deserialize_with = "f32_from_string_or_number")]
    pub monthly_battery_discharge_ratio: f32, // div 100

    #[serde(rename = "gvForUse", deserialize_with = "f32_from_string_or_number")]
    pub monthly_solar_generation: f32,
    #[serde(rename = "gvForUseRatio", deserialize_with = "f32_from_string_or_number")]
    pub monthly_solar_generation_ratio: f32,

    #[serde(rename = "gvForCharge", deserialize_with = "f32_from_string_or_number")]
    pub monthly_battery_charge: f32, // div 100
    #[serde(rename = "gvForChargeRatio", deserialize_with = "f32_from_string_or_number")]
    pub monthly_battery_charge_ratio: f32, // round
}

impl ProductionAndConsumption {
    pub fn normalize(&mut self) {
        self.monthly_grid_ratio = self.monthly_grid_ratio.round() / 100.0;
        self.monthly_solar_usage_ratio = self.monthly_solar_usage_ratio.round() / 100.0;
        self.monthly_battery_discharge_ratio = self.monthly_battery_discharge_ratio.round() / 100.0;
        self.monthly_solar_generation_ratio = self.monthly_solar_generation_ratio.round() / 100.0;
        self.monthly_battery_charge_ratio = self.monthly_battery_charge_ratio.round() / 100.0;

        self.monthly_grid = self.monthly_grid * 1000.0;
        self.monthly_solar_usage = self.monthly_solar_usage * 1000.0;
        self.monthly_battery_discharge = self.monthly_battery_discharge * 1000.0;
        self.monthly_solar_generation = self.monthly_solar_generation * 1000.0;
        self.monthly_battery_charge = self.monthly_battery_charge * 1000.0;
    }
}