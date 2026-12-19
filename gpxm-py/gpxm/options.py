from __future__ import annotations

from dataclasses import dataclass

from .exceptions import InvalidFormatError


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
    include_ele: bool = True
    include_time: bool = True
    include_sensors: bool = False

    @classmethod
    def preserve(cls) -> Options:
        return cls()

    @classmethod
    def clean_default(cls) -> Options:
        return cls(
            clean=True,
            remove_heart_rate=True,
            remove_cadence=True,
            remove_power=True,
            remove_temperature=True,
            remove_sensors=True,
            include_ele=True,
            include_time=True,
            include_sensors=False,
        )

    @classmethod
    def minimal(cls) -> Options:
        return cls(
            clean=True,
            strip_extensions=True,
            remove_heart_rate=True,
            remove_cadence=True,
            remove_power=True,
            remove_temperature=True,
            remove_sensors=True,
            remove_vendor_metadata=True,
            include_ele=False,
            include_time=False,
            include_sensors=False,
        )

    @classmethod
    def with_sensors(cls) -> Options:
        return cls(
            include_ele=True,
            include_time=True,
            include_sensors=True,
        )

    @classmethod
    def strip_all_extensions(cls) -> Options:
        return cls(
            clean=True,
            strip_extensions=True,
            include_ele=True,
            include_time=True,
            include_sensors=False,
        )

    def should_clean(self) -> bool:
        return any(
            [
                self.clean,
                self.strip_extensions,
                self.remove_heart_rate,
                self.remove_cadence,
                self.remove_power,
                self.remove_temperature,
                self.remove_sensors,
                self.remove_vendor_metadata,
            ]
        )

    def apply_remove_list(self, raw: str) -> Options:
        self.clean = True
        for item in raw.lower().split(","):
            token = item.strip()
            if not token:
                continue
            if token in ("heart-rate", "hr"):
                self.remove_heart_rate = True
            elif token in ("cadence", "cad"):
                self.remove_cadence = True
            elif token == "power":
                self.remove_power = True
            elif token in ("temperature", "temp", "atemp"):
                self.remove_temperature = True
            elif token == "sensors":
                self.remove_sensors = True
            elif token == "vendor":
                self.remove_vendor_metadata = True
            elif token in ("ele", "elevation"):
                self.include_ele = False
            elif token == "time":
                self.include_time = False
            else:
                raise InvalidFormatError(f"Unknown remove target: {token}")
        return self

    def apply_keep_sensors(self, raw: str) -> Options:
        self.include_sensors = True
        self.remove_heart_rate = True
        self.remove_cadence = True
        self.remove_power = True
        self.remove_temperature = True

        for item in raw.lower().split(","):
            token = item.strip()
            if not token:
                continue
            if token in ("heart-rate", "hr"):
                self.remove_heart_rate = False
            elif token in ("cadence", "cad"):
                self.remove_cadence = False
            elif token == "power":
                self.remove_power = False
            elif token in ("temperature", "temp", "atemp"):
                self.remove_temperature = False
            else:
                raise InvalidFormatError(f"Unknown sensor name: {token}")

        if (
            self.remove_heart_rate
            and self.remove_cadence
            and self.remove_power
            and self.remove_temperature
        ):
            self.include_sensors = False

        return self

    def wants_any_sensor(self) -> bool:
        if not self.include_sensors or self.strip_extensions:
            return False
        return (
            not self.remove_heart_rate
            or not self.remove_cadence
            or not self.remove_power
            or not self.remove_temperature
        )