use crate::client::{EnergyFlow, ProductionAndConsumption, Station, WeatherItem};

pub struct GaugeVec {
    name: String,
    help: String,
    samples: String,
}

impl GaugeVec {
    fn new(name: &str, help: &str) -> Self {
        let help_str = format!("# HELP {name} {help}\n# TYPE {name} gauge\n");
        log::debug!("Creating GaugeVec: name={}, help={}", name, help);
        Self {
            name: name.to_string(),
            help: help_str,
            samples: String::new(),
        }
    }

    pub fn set(mut self, value: &str) -> Self {
        let formatted = format_number(value);
        let sample = format!("{} {}", self.name, formatted);
        self.samples = sample;
        Self { ..self }
    }

    fn render(&mut self) -> String {
        log::debug!("Rendering GaugeVec: {}", self.name);
        format!("{}{}", self.help, self.samples)
    }
}

fn format_number(number: &str) -> String {
    log::debug!("Formatting number: {}", number);
    if let Ok(num) = number.parse::<f64>() {
        if !num.is_finite() {
            log::debug!("Number is not finite, returning 0");
            return "0".to_string()
        }

        if num.fract() == 0.0 {
            log::debug!("Number is integer: {}", num);
            (num as i64).to_string()
        } else {
            log::debug!("Number is float: {}", num);
            num.to_string()
        }
    } else {
        log::debug!("Failed to parse number, returning 0");
        "0".to_string()
    }
}

pub struct DeyeMetrics {
    metrics: Vec<GaugeVec>,
}

impl DeyeMetrics {
    pub fn new(
        energy_flow: &EnergyFlow,
        weather: &WeatherItem,
        pnc: &ProductionAndConsumption,
        station: &Station,
    ) -> Self {
        let metrics: Vec<GaugeVec> = vec![
            GaugeVec::new("battery_soc_ratio", "Battery state of charge as a ratio (0.0 to 1.0)").set(&energy_flow.battery_soc_ratio.to_string()),
            GaugeVec::new("battery_discharge", "Current battery discharge power in Watts").set(&energy_flow.battery_discharge.to_string()),
            GaugeVec::new("load_power", "Total real-time power consumption by the load in Watts").set(&energy_flow.load_power.to_string()),
            GaugeVec::new("grid_import", "Real-time power imported from the utility grid (PLN) in Watts").set(&energy_flow.grid_import.to_string()),
            GaugeVec::new("solar_generation", "Real-time solar photovoltaic power production in Watts").set(&energy_flow.solar_generation.to_string()),
            GaugeVec::new("solar_generation_daily", "Total solar energy produced today in kilowatt-hours (kWh)").set(&energy_flow.solar_generation_daily.to_string()),

            GaugeVec::new("temperature", "Current ambient outdoor temperature in degrees Celsius").set(&weather.temperature.to_string()),
            GaugeVec::new("humidity", "Current outdoor relative humidity percentage (0-100)").set(&weather.humidity.to_string()),

            GaugeVec::new("monthly_grid", "Total energy imported from grid this month in Watts").set(&pnc.monthly_grid.to_string()),
            GaugeVec::new("monthly_grid_ratio", "Proportion of grid energy in total monthly consumption (0.0 to 1.0)").set(&pnc.monthly_grid_ratio.to_string()),

            GaugeVec::new("monthly_solar_usage", "Monthly total of solar energy consumed directly by the load in Watts").set(&pnc.monthly_solar_usage.to_string()),
            GaugeVec::new("monthly_solar_usage_ratio", "Ratio of load demand met by solar energy this month (0.0 to 1.0)").set(&pnc.monthly_solar_usage_ratio.to_string()),

            GaugeVec::new("monthly_battery_discharge", "Monthly total of energy supplied to the load from the battery in Watts").set(&pnc.monthly_battery_discharge.to_string()),
            GaugeVec::new("monthly_battery_discharge_ratio", "Ratio of load demand met by battery storage this month (0.0 to 1.0)").set(&pnc.monthly_battery_discharge_ratio.to_string()),

            GaugeVec::new("monthly_solar_generation", "Total cumulative solar energy generated this month in Watts").set(&pnc.monthly_solar_generation.to_string()),
            GaugeVec::new("monthly_solar_generation_ratio", "Ratio of generated solar energy used vs stored this month (0.0 to 1.0)").set(&pnc.monthly_solar_generation_ratio.to_string()),

            GaugeVec::new("monthly_battery_charge", "Total energy used to charge the battery this month in Watts").set(&pnc.monthly_battery_charge.to_string()),
            GaugeVec::new("monthly_battery_charge_ratio", "Proportion of solar generation diverted to battery charging (0.0 to 1.0)").set(&pnc.monthly_battery_charge_ratio.to_string()),

            GaugeVec::new("network_status", "Network connectivity status (0: NORMAL, 1: PARTIAL_OFFLINE, 2: ALL_OFFLINE, 3: NO_DEVICE, 4: UNKNOWN)").set(&energy_flow.network_status),
            GaugeVec::new("installed_capacity", "Total rated peak power capacity of the PV installation in kWp").set(&station.installed_capacity),
        ];

        Self { metrics }
    }

    pub fn export_metrics(&mut self) -> String {
       log::debug!("Exporting metrics");

       self.metrics.sort_by(|a, b| a.name.cmp(&b.name));
       self.metrics.iter_mut()
           .filter_map(|m| {
               if !m.samples.is_empty() {
                   log::debug!("Rendering metric: {}", m.name);
                   Some(m.render())
               } else {
                   log::debug!("Skipping empty metric: {}", m.name);
                   None
               }
           })
           .collect::<Vec<String>>()
           .join("\n")
    }
}