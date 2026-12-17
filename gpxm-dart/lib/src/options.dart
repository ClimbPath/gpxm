final class GpxmOptions {
  bool clean;
  bool stripExtensions;
  bool removeHeartRate;
  bool removeCadence;
  bool removePower;
  bool removeTemperature;
  bool removeSensors;
  bool removeVendorMetadata;

  GpxmOptions({
    this.clean = false,
    this.stripExtensions = false,
    this.removeHeartRate = false,
    this.removeCadence = false,
    this.removePower = false,
    this.removeTemperature = false,
    this.removeSensors = false,
    this.removeVendorMetadata = false,
  });

  factory GpxmOptions.preserve() => GpxmOptions();

  factory GpxmOptions.clean() => GpxmOptions(
        clean: true,
        removeHeartRate: true,
        removeCadence: true,
        removePower: true,
        removeTemperature: true,
        removeSensors: true,
      );

  factory GpxmOptions.stripExtensions() => GpxmOptions(
        clean: true,
        stripExtensions: true,
      );

  bool get shouldClean =>
      clean ||
      stripExtensions ||
      removeHeartRate ||
      removeCadence ||
      removePower ||
      removeTemperature ||
      removeSensors ||
      removeVendorMetadata;
}