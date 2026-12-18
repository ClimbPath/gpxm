package gpxm

type Options struct {
	Clean                bool
	StripExtensions      bool
	RemoveHeartRate      bool
	RemoveCadence        bool
	RemovePower          bool
	RemoveTemperature    bool
	RemoveSensors        bool
	RemoveVendorMetadata bool
}

func PreserveOptions() Options {
	return Options{}
}

func CleanOptions() Options {
	return Options{
		Clean:             true,
		RemoveHeartRate:   true,
		RemoveCadence:     true,
		RemovePower:       true,
		RemoveTemperature: true,
		RemoveSensors:     true,
	}
}

func StripExtensionsOptions() Options {
	return Options{
		Clean:           true,
		StripExtensions: true,
	}
}

func (o Options) ShouldClean() bool {
	return o.Clean || o.StripExtensions || o.RemoveHeartRate || o.RemoveCadence ||
		o.RemovePower || o.RemoveTemperature || o.RemoveSensors || o.RemoveVendorMetadata
}