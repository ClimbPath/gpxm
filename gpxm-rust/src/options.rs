#[derive(Debug, Clone, Default)]
pub struct Options {
    pub clean: bool,
    pub strip_extensions: bool,
    pub remove_heart_rate: bool,
    pub remove_cadence: bool,
    pub remove_power: bool,
    pub remove_temperature: bool,
    pub remove_sensors: bool,
    pub remove_vendor_metadata: bool,
}

impl Options {
    pub fn preserve() -> Self {
        Self::default()
    }

    pub fn clean_default() -> Self {
        Self {
            clean: true,
            remove_heart_rate: true,
            remove_cadence: true,
            remove_power: true,
            remove_temperature: true,
            remove_sensors: true,
            ..Self::default()
        }
    }

    pub fn strip_extensions() -> Self {
        Self {
            clean: true,
            strip_extensions: true,
            ..Self::default()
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
}