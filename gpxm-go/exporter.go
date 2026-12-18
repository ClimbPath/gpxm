package gpxm

import (
	"encoding/json"
	"fmt"
	"math"
	"strconv"
	"strings"
	"time"
)

type Exporter struct{}

type geoJSONCollection struct {
	Type     string           `json:"type"`
	Features []geoJSONFeature `json:"features"`
}

type geoJSONFeature struct {
	Type       string            `json:"type"`
	Properties geoJSONProperties `json:"properties"`
	Geometry   geoJSONGeometry   `json:"geometry"`
}

type geoJSONProperties struct {
	Name    string `json:"name"`
	Type    string `json:"type"`
	Creator string `json:"creator"`
	Points  int    `json:"points"`
}

type geoJSONGeometry struct {
	Type        string      `json:"type"`
	Coordinates [][]float64 `json:"coordinates"`
}

func (e Exporter) ToGeoJSON(track Track) (string, error) {
	coords := make([][]float64, 0, len(track.Points))
	for _, p := range track.Points {
		if p.Ele != nil {
			coords = append(coords, []float64{p.Lon, p.Lat, *p.Ele})
		} else {
			coords = append(coords, []float64{p.Lon, p.Lat})
		}
	}
	collection := geoJSONCollection{
		Type: "FeatureCollection",
		Features: []geoJSONFeature{
			{
				Type: "Feature",
				Properties: geoJSONProperties{
					Name:    track.Name,
					Type:    track.Type,
					Creator: track.Creator,
					Points:  len(track.Points),
				},
				Geometry: geoJSONGeometry{
					Type:        "LineString",
					Coordinates: coords,
				},
			},
		},
	}
	raw, err := json.Marshal(collection)
	if err != nil {
		return "", invalidFormat("failed to encode GeoJSON")
	}
	return string(raw), nil
}

func (e Exporter) ToPolyline(track Track) string {
	var b strings.Builder
	var prevLat, prevLon int64
	for _, p := range track.Points {
		lat := int64(math.Round(p.Lat * 100000.0))
		lon := int64(math.Round(p.Lon * 100000.0))
		encodePolylineValue(lat-prevLat, &b)
		encodePolylineValue(lon-prevLon, &b)
		prevLat = lat
		prevLon = lon
	}
	return b.String()
}

func encodePolylineValue(value int64, b *strings.Builder) {
	var v int64
	if value < 0 {
		v = ^(value << 1)
	} else {
		v = value << 1
	}
	for v >= 0x20 {
		b.WriteByte(byte((0x20 | (v & 0x1F)) + 63))
		v >>= 5
	}
	b.WriteByte(byte(v + 63))
}

func (e Exporter) ToCSV(track Track) string {
	var b strings.Builder
	b.WriteString("lat,lon,ele,time,hr,cad,power,atemp\n")
	for _, p := range track.Points {
		ele := ""
		if p.Ele != nil {
			ele = fmt.Sprintf("%.1f", *p.Ele)
		}
		ts := ""
		if p.Time != nil {
			ts = time.Unix(*p.Time, 0).UTC().Format("2006-01-02T15:04:05Z")
		}
		hr := ""
		if p.HR != nil {
			hr = strconv.FormatInt(*p.HR, 10)
		}
		cad := ""
		if p.Cad != nil {
			cad = strconv.FormatInt(*p.Cad, 10)
		}
		power := ""
		if p.Power != nil {
			power = strconv.FormatInt(*p.Power, 10)
		}
		atemp := ""
		if p.ATemp != nil {
			atemp = fmt.Sprintf("%.1f", *p.ATemp)
		}
		fmt.Fprintf(&b, "%.7f,%.7f,%s,%s,%s,%s,%s,%s\n", p.Lat, p.Lon, ele, ts, hr, cad, power, atemp)
	}
	return b.String()
}