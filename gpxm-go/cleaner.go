package gpxm

import (
	"bytes"
	"encoding/xml"
	"io"
	"strings"
)

const (
	garminTPX1     = "http://www.garmin.com/xmlschemas/TrackPointExtension/v1"
	garminTPX2     = "http://www.garmin.com/xmlschemas/TrackPointExtension/v2"
	garminPowerNS  = "http://www.garmin.com/xmlschemas/PowerExtension/v1"
	garminGpxExtNS = "http://www.garmin.com/xmlschemas/GpxExtensions/v3"
	cluetrustNS    = "http://www.cluetrust.com/XML/GPXDATA/1/0"
)

var extraSensorNames = map[string]bool{
	"depth":            true,
	"speed":            true,
	"course":           true,
	"bearing":          true,
	"distance":         true,
	"seaLevelPressure": true,
}

type Cleaner struct{}

func (c Cleaner) Clean(gpxData []byte, opts Options) ([]byte, error) {
	if !opts.ShouldClean() {
		return gpxData, nil
	}

	decoder := xml.NewDecoder(bytes.NewReader(gpxData))
	var out bytes.Buffer
	encoder := xml.NewEncoder(&out)

	inExtensions := 0
	skipDepth := 0

	for {
		tok, err := decoder.Token()
		if err == io.EOF {
			break
		}
		if err != nil {
			return nil, invalidFormat("failed to parse GPX XML during cleaning")
		}

		switch t := tok.(type) {
		case xml.StartElement:
			if skipDepth > 0 {
				skipDepth++
				continue
			}
			if t.Name.Local == "extensions" {
				if opts.StripExtensions {
					skipDepth = 1
					continue
				}
				inExtensions++
			} else if inExtensions > 0 && shouldDropElement(t.Name, opts) {
				skipDepth = 1
				continue
			}
			if err := encoder.EncodeToken(t); err != nil {
				return nil, invalidFormat("failed to encode cleaned GPX XML")
			}
		case xml.EndElement:
			if skipDepth > 0 {
				skipDepth--
				continue
			}
			if t.Name.Local == "extensions" && inExtensions > 0 {
				inExtensions--
			}
			if err := encoder.EncodeToken(t); err != nil {
				return nil, invalidFormat("failed to encode cleaned GPX XML")
			}
		default:
			if skipDepth > 0 {
				continue
			}
			if err := encoder.EncodeToken(tok); err != nil {
				return nil, invalidFormat("failed to encode cleaned GPX XML")
			}
		}
	}

	if err := encoder.Flush(); err != nil {
		return nil, invalidFormat("failed to flush cleaned GPX XML")
	}
	return out.Bytes(), nil
}

func shouldDropElement(name xml.Name, opts Options) bool {
	ns := name.Space
	local := name.Local

	if opts.RemoveVendorMetadata && ns == garminGpxExtNS {
		return true
	}

	if ns == garminTPX1 || ns == garminTPX2 {
		if opts.RemoveHeartRate && local == "hr" {
			return true
		}
		if opts.RemoveCadence && local == "cad" {
			return true
		}
		if opts.RemoveTemperature && local == "atemp" {
			return true
		}
		if opts.RemoveSensors && extraSensorNames[local] {
			return true
		}
	}

	if ns == garminPowerNS && opts.RemovePower && local == "PowerInWatts" {
		return true
	}

	if ns == cluetrustNS {
		if opts.RemoveHeartRate && local == "hr" {
			return true
		}
		if opts.RemoveCadence && local == "cadence" {
			return true
		}
		if opts.RemoveTemperature && local == "temp" {
			return true
		}
		if opts.RemoveSensors && extraSensorNames[local] {
			return true
		}
	}

	if opts.RemovePower && strings.EqualFold(local, "power") {
		return true
	}
	if opts.RemoveSensors && extraSensorNames[local] {
		return true
	}

	return false
}