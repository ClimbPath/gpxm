export class Options {
  constructor({
    clean = false,
    stripExtensions = false,
    removeHeartRate = false,
    removeCadence = false,
    removePower = false,
    removeTemperature = false,
    removeSensors = false,
    removeVendorMetadata = false,
    includeEle = true,
    includeTime = true,
    includeSensors = false,
  } = {}) {
    this.clean = clean;
    this.stripExtensions = stripExtensions;
    this.removeHeartRate = removeHeartRate;
    this.removeCadence = removeCadence;
    this.removePower = removePower;
    this.removeTemperature = removeTemperature;
    this.removeSensors = removeSensors;
    this.removeVendorMetadata = removeVendorMetadata;
    this.includeEle = includeEle;
    this.includeTime = includeTime;
    this.includeSensors = includeSensors;
  }

  static preserve() {
    return new Options();
  }

  static cleanDefault() {
    return new Options({
      clean: true,
      removeHeartRate: true,
      removeCadence: true,
      removePower: true,
      removeTemperature: true,
      removeSensors: true,
      includeEle: true,
      includeTime: true,
      includeSensors: false,
    });
  }

  static minimal() {
    return new Options({
      clean: true,
      stripExtensions: true,
      removeHeartRate: true,
      removeCadence: true,
      removePower: true,
      removeTemperature: true,
      removeSensors: true,
      removeVendorMetadata: true,
      includeEle: false,
      includeTime: false,
      includeSensors: false,
    });
  }

  static withSensors() {
    return new Options({
      includeEle: true,
      includeTime: true,
      includeSensors: true,
    });
  }

  static stripExtensions() {
    return new Options({
      clean: true,
      stripExtensions: true,
      includeEle: true,
      includeTime: true,
      includeSensors: false,
    });
  }

  shouldClean() {
    return (
      this.clean ||
      this.stripExtensions ||
      this.removeHeartRate ||
      this.removeCadence ||
      this.removePower ||
      this.removeTemperature ||
      this.removeSensors ||
      this.removeVendorMetadata
    );
  }

  applyRemoveList(raw) {
    this.clean = true;
    for (const item of String(raw).toLowerCase().split(',')) {
      const token = item.trim();
      if (!token) continue;
      if (token === 'heart-rate' || token === 'hr') {
        this.removeHeartRate = true;
      } else if (token === 'cadence' || token === 'cad') {
        this.removeCadence = true;
      } else if (token === 'power') {
        this.removePower = true;
      } else if (token === 'temperature' || token === 'temp' || token === 'atemp') {
        this.removeTemperature = true;
      } else if (token === 'sensors') {
        this.removeSensors = true;
      } else if (token === 'vendor') {
        this.removeVendorMetadata = true;
      } else if (token === 'ele' || token === 'elevation') {
        this.includeEle = false;
      } else if (token === 'time') {
        this.includeTime = false;
      } else {
        throw new Error(`Unknown remove target: ${token}`);
      }
    }
    return this;
  }

  applyKeepSensors(raw) {
    this.includeSensors = true;
    this.removeHeartRate = true;
    this.removeCadence = true;
    this.removePower = true;
    this.removeTemperature = true;

    for (const item of String(raw).toLowerCase().split(',')) {
      const token = item.trim();
      if (!token) continue;
      if (token === 'heart-rate' || token === 'hr') {
        this.removeHeartRate = false;
      } else if (token === 'cadence' || token === 'cad') {
        this.removeCadence = false;
      } else if (token === 'power') {
        this.removePower = false;
      } else if (token === 'temperature' || token === 'temp' || token === 'atemp') {
        this.removeTemperature = false;
      } else {
        throw new Error(`Unknown sensor name: ${token}`);
      }
    }

    if (
      this.removeHeartRate &&
      this.removeCadence &&
      this.removePower &&
      this.removeTemperature
    ) {
      this.includeSensors = false;
    }

    return this;
  }

  wantsAnySensor() {
    if (!this.includeSensors || this.stripExtensions) {
      return false;
    }
    return (
      !this.removeHeartRate ||
      !this.removeCadence ||
      !this.removePower ||
      !this.removeTemperature
    );
  }
}