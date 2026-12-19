import 'exceptions.dart';

final class GpxmOptions {
  bool clean;
  bool stripExtensions;
  bool removeHeartRate;
  bool removeCadence;
  bool removePower;
  bool removeTemperature;
  bool removeSensors;
  bool removeVendorMetadata;
  bool includeEle;
  bool includeTime;
  bool includeSensors;

  GpxmOptions({
    this.clean = false,
    this.stripExtensions = false,
    this.removeHeartRate = false,
    this.removeCadence = false,
    this.removePower = false,
    this.removeTemperature = false,
    this.removeSensors = false,
    this.removeVendorMetadata = false,
    this.includeEle = true,
    this.includeTime = true,
    this.includeSensors = false,
  });

  factory GpxmOptions.preserve() => GpxmOptions();

  factory GpxmOptions.clean() => GpxmOptions(
        clean: true,
        removeHeartRate: true,
        removeCadence: true,
        removePower: true,
        removeTemperature: true,
        removeSensors: true,
        includeEle: true,
        includeTime: true,
        includeSensors: false,
      );

  factory GpxmOptions.minimal() => GpxmOptions(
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
      );

  factory GpxmOptions.withSensors() => GpxmOptions(
        includeEle: true,
        includeTime: true,
        includeSensors: true,
      );

  factory GpxmOptions.stripExtensions() => GpxmOptions(
        clean: true,
        stripExtensions: true,
        includeEle: true,
        includeTime: true,
        includeSensors: false,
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

  GpxmOptions applyRemoveList(String raw) {
    clean = true;
    for (final item in raw.toLowerCase().split(',')) {
      final token = item.trim();
      if (token.isEmpty) {
        continue;
      }
      switch (token) {
        case 'heart-rate':
        case 'hr':
          removeHeartRate = true;
          break;
        case 'cadence':
        case 'cad':
          removeCadence = true;
          break;
        case 'power':
          removePower = true;
          break;
        case 'temperature':
        case 'temp':
        case 'atemp':
          removeTemperature = true;
          break;
        case 'sensors':
          removeSensors = true;
          break;
        case 'vendor':
          removeVendorMetadata = true;
          break;
        case 'ele':
        case 'elevation':
          includeEle = false;
          break;
        case 'time':
          includeTime = false;
          break;
        default:
          throw InvalidFormatException('Unknown remove target: $token');
      }
    }
    return this;
  }

  GpxmOptions applyKeepSensors(String raw) {
    includeSensors = true;
    removeHeartRate = true;
    removeCadence = true;
    removePower = true;
    removeTemperature = true;

    for (final item in raw.toLowerCase().split(',')) {
      final token = item.trim();
      if (token.isEmpty) {
        continue;
      }
      switch (token) {
        case 'heart-rate':
        case 'hr':
          removeHeartRate = false;
          break;
        case 'cadence':
        case 'cad':
          removeCadence = false;
          break;
        case 'power':
          removePower = false;
          break;
        case 'temperature':
        case 'temp':
        case 'atemp':
          removeTemperature = false;
          break;
        default:
          throw InvalidFormatException('Unknown sensor name: $token');
      }
    }

    if (removeHeartRate &&
        removeCadence &&
        removePower &&
        removeTemperature) {
      includeSensors = false;
    }

    return this;
  }

  bool get wantsAnySensor {
    if (!includeSensors || stripExtensions) {
      return false;
    }
    return !removeHeartRate ||
        !removeCadence ||
        !removePower ||
        !removeTemperature;
  }
}