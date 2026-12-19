package gpxm

import (
	"fmt"
	"strings"
)

type Options struct {
	Clean                bool
	StripExtensions      bool
	RemoveHeartRate      bool
	RemoveCadence        bool
	RemovePower          bool
	RemoveTemperature    bool
	RemoveSensors        bool
	RemoveVendorMetadata bool
	IncludeEle           bool
	IncludeTime          bool
	IncludeSensors       bool
}

func PreserveOptions() Options {
	return Options{
		IncludeEle:  true,
		IncludeTime: true,
	}
}

func CleanOptions() Options {
	return Options{
		Clean:             true,
		RemoveHeartRate:   true,
		RemoveCadence:     true,
		RemovePower:       true,
		RemoveTemperature: true,
		RemoveSensors:     true,
		IncludeEle:        true,
		IncludeTime:       true,
		IncludeSensors:    false,
	}
}

func MinimalOptions() Options {
	return Options{
		Clean:                true,
		StripExtensions:      true,
		RemoveHeartRate:      true,
		RemoveCadence:        true,
		RemovePower:          true,
		RemoveTemperature:    true,
		RemoveSensors:        true,
		RemoveVendorMetadata: true,
		IncludeEle:           false,
		IncludeTime:          false,
		IncludeSensors:       false,
	}
}

func WithSensorsOptions() Options {
	return Options{
		IncludeEle:     true,
		IncludeTime:    true,
		IncludeSensors: true,
	}
}

func StripExtensionsOptions() Options {
	return Options{
		Clean:           true,
		StripExtensions: true,
		IncludeEle:      true,
		IncludeTime:     true,
		IncludeSensors:  false,
	}
}

func (o Options) ShouldClean() bool {
	return o.Clean ||
		o.StripExtensions ||
		o.RemoveHeartRate ||
		o.RemoveCadence ||
		o.RemovePower ||
		o.RemoveTemperature ||
		o.RemoveSensors ||
		o.RemoveVendorMetadata
}

func (o *Options) ApplyRemoveList(raw string) error {
	o.Clean = true
	for _, item := range strings.Split(strings.ToLower(raw), ",") {
		token := strings.TrimSpace(item)
		if token == "" {
			continue
		}
		switch token {
		case "heart-rate", "hr":
			o.RemoveHeartRate = true
		case "cadence", "cad":
			o.RemoveCadence = true
		case "power":
			o.RemovePower = true
		case "temperature", "temp", "atemp":
			o.RemoveTemperature = true
		case "sensors":
			o.RemoveSensors = true
		case "vendor":
			o.RemoveVendorMetadata = true
		case "ele", "elevation":
			o.IncludeEle = false
		case "time":
			o.IncludeTime = false
		default:
			return fmt.Errorf("%w: unknown remove target: %s", ErrInvalidFormat, token)
		}
	}
	return nil
}

func (o *Options) ApplyKeepSensors(raw string) error {
	o.IncludeSensors = true
	o.RemoveHeartRate = true
	o.RemoveCadence = true
	o.RemovePower = true
	o.RemoveTemperature = true

	for _, item := range strings.Split(strings.ToLower(raw), ",") {
		token := strings.TrimSpace(item)
		if token == "" {
			continue
		}
		switch token {
		case "heart-rate", "hr":
			o.RemoveHeartRate = false
		case "cadence", "cad":
			o.RemoveCadence = false
		case "power":
			o.RemovePower = false
		case "temperature", "temp", "atemp":
			o.RemoveTemperature = false
		default:
			return fmt.Errorf("%w: unknown sensor name: %s", ErrInvalidFormat, token)
		}
	}

	if o.RemoveHeartRate && o.RemoveCadence && o.RemovePower && o.RemoveTemperature {
		o.IncludeSensors = false
	}
	return nil
}