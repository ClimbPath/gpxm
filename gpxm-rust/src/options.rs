use crate::error::{GpxmError, Result};

#[derive(Debug, Clone)]
pub struct Options {
    pub clean: bool,
    pub strip_extensions: bool,
    pub remove_heart_rate: bool,
    pub remove_cadence: bool,
    pub remove_power: bool,
    pub remove_temperature: bool,
    pub remove_sensors: bool,
    pub remove_vendor_metadata: bool,
    pub include_ele: bool,
    pub include_time: bool,
    pub include_sensors: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self::preserve()
    }
}

impl Options {
    pub fn preserve() -> Self {
        Self {
            clean: false,
            strip_extensions: false,
            remove_heart_rate: false,
            remove_cadence: false,
            remove_power: false,
            remove_temperature: false,
            remove_sensors: false,
            remove_vendor_metadata: false,
            include_ele: true,
            include_time: true,
            include_sensors: false,
        }
    }

    pub fn clean_default() -> Self {
        Self {
            clean: true,
            strip_extensions: false,
            remove_heart_rate: true,
            remove_cadence: true,
            remove_power: true,
            remove_temperature: true,
            remove_sensors: true,
            remove_vendor_metadata: false,
            include_ele: true,
            include_time: true,
            include_sensors: false,
        }
    }

    pub fn minimal() -> Self {
        Self {
            clean: true,
            strip_extensions: true,
            remove_heart_rate: true,
            remove_cadence: true,
            remove_power: true,
            remove_temperature: true,
            remove_sensors: true,
            remove_vendor_metadata: true,
            include_ele: false,
            include_time: false,
            include_sensors: false,
        }
    }

    pub fn with_sensors() -> Self {
        Self {
            clean: false,
            strip_extensions: false,
            remove_heart_rate: false,
            remove_cadence: false,
            remove_power: false,
            remove_temperature: false,
            remove_sensors: false,
            remove_vendor_metadata: false,
            include_ele: true,
            include_time: true,
            include_sensors: true,
        }
    }

    pub fn strip_extensions() -> Self {
        Self {
            clean: true,
            strip_extensions: true,
            remove_heart_rate: false,
            remove_cadence: false,
            remove_power: false,
            remove_temperature: false,
            remove_sensors: false,
            remove_vendor_metadata: false,
            include_ele: true,
            include_time: true,
            include_sensors: false,
        }
    }

    pub fn should_clean(&self) -> bool {
        self.clean
            || self.strip_extensions
            || self.remove_heart_rate
            || self.remove_cadence
            || self.remove_power
            || self.remove_temperature
            || self.remove_sensors
            || self.remove_vendor_metadata
    }

    pub fn apply_remove_list(&mut self, raw: &str) -> Result<&mut Self> {
        self.clean = true;
        for item in raw.to_ascii_lowercase().split(',') {
            let token = item.trim();
            if token.is_empty() {
                continue;
            }
            match token {
                "heart-rate" | "hr" => self.remove_heart_rate = true,
                "cadence" | "cad" => self.remove_cadence = true,
                "power" => self.remove_power = true,
                "temperature" | "temp" | "atemp" => self.remove_temperature = true,
                "sensors" => self.remove_sensors = true,
                "vendor" => self.remove_vendor_metadata = true,
                "ele" | "elevation" => self.include_ele = false,
                "time" => self.include_time = false,
                _ => {
                    return Err(GpxmError::InvalidFormat(format!(
                        "Unknown remove target: {token}"
                    )));
                }
            }
        }
        Ok(self)
    }

    pub fn apply_keep_sensors(&mut self, raw: &str) -> Result<&mut Self> {
        self.include_sensors = true;
        self.remove_heart_rate = true;
        self.remove_cadence = true;
        self.remove_power = true;
        self.remove_temperature = true;

        for item in raw.to_ascii_lowercase().split(',') {
            let token = item.trim();
            if token.is_empty() {
                continue;
            }
            match token {
                "heart-rate" | "hr" => self.remove_heart_rate = false,
                "cadence" | "cad" => self.remove_cadence = false,
                "power" => self.remove_power = false,
                "temperature" | "temp" | "atemp" => self.remove_temperature = false,
                _ => {
                    return Err(GpxmError::InvalidFormat(format!(
                        "Unknown sensor name: {token}"
                    )));
                }
            }
        }

        if self.remove_heart_rate
            && self.remove_cadence
            && self.remove_power
            && self.remove_temperature
        {
            self.include_sensors = false;
        }

        Ok(self)
    }
}