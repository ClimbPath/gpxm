export class Options {
    constructor(init = {}) {
        this.clean = Boolean(init.clean ?? false);
        this.stripExtensions = Boolean(init.stripExtensions ?? false);
        this.removeHeartRate = Boolean(init.removeHeartRate ?? false);
        this.removeCadence = Boolean(init.removeCadence ?? false);
        this.removePower = Boolean(init.removePower ?? false);
        this.removeTemperature = Boolean(init.removeTemperature ?? false);
        this.removeSensors = Boolean(init.removeSensors ?? false);
        this.removeVendorMetadata = Boolean(init.removeVendorMetadata ?? false);
    }

    static preserve() {
        return new Options();
    }

    static clean() {
        return new Options({
            clean: true,
            removeHeartRate: true,
            removeCadence: true,
            removePower: true,
            removeTemperature: true,
            removeSensors: true,
        });
    }

    static stripExtensions() {
        return new Options({
            clean: true,
            stripExtensions: true,
        });
    }

    shouldClean() {
        return this.clean
            || this.stripExtensions
            || this.removeHeartRate
            || this.removeCadence
            || this.removePower
            || this.removeTemperature
            || this.removeSensors
            || this.removeVendorMetadata;
    }
}