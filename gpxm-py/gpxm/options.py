from dataclasses import dataclass


@dataclass
class Options:
    clean: bool = False
    strip_extensions: bool = False
    remove_heart_rate: bool = False
    remove_cadence: bool = False
    remove_power: bool = False
    remove_temperature: bool = False
    remove_sensors: bool = False
    remove_vendor_metadata: bool = False

    @classmethod
    def preserve(cls) -> "Options":
        return cls()

    @classmethod
    def clean_default(cls) -> "Options":
        return cls(
            clean=True,
            remove_heart_rate=True,
            remove_cadence=True,
            remove_power=True,
            remove_temperature=True,
            remove_sensors=True,
        )

    @classmethod
    def strip_all_extensions(cls) -> "Options":
        return cls(
            clean=True,
            strip_extensions=True,
        )

    def should_clean(self) -> bool:
        return (
            self.clean
            or self.strip_extensions
            or self.remove_heart_rate
            or self.remove_cadence
            or self.remove_power
            or self.remove_temperature
            or self.remove_sensors
            or self.remove_vendor_metadata
        )