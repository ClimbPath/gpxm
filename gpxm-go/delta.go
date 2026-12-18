package gpxm

import (
	"bytes"
	"encoding/xml"
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"
	"time"
)

const (
	latLonScale = 10000000.0
	eleScale    = 10.0
	tempScale   = 10.0
)

type Point struct {
	Lat   float64
	Lon   float64
	Ele   *float64
	Time  *int64
	HR    *int64
	Cad   *int64
	Power *int64
	ATemp *float64
}

type Track struct {
	Creator string
	Name    string
	Type    string
	Points  []Point
}

type DeltaCodec struct{}

func (d DeltaCodec) ParseGPX(gpxData []byte) (Track, error) {
	decoder := xml.NewDecoder(bytes.NewReader(gpxData))
	var track Track
	rootSeen := false
	inTrk := false
	inExtensions := false
	var currentPoint *Point
	var stack []xml.Name
	var textBuf strings.Builder

	for {
		tok, err := decoder.Token()
		if err == io.EOF {
			break
		}
		if err != nil {
			return Track{}, invalidFormat("failed to parse GPX XML")
		}

		switch t := tok.(type) {
		case xml.StartElement:
			textBuf.Reset()
			if !rootSeen {
				rootSeen = true
				if t.Name.Local != "gpx" {
					return Track{}, invalidFormat("root XML element must be <gpx>")
				}
				for _, attr := range t.Attr {
					if attr.Name.Local == "creator" {
						track.Creator = attr.Value
					}
				}
			}
			if t.Name.Local == "trk" {
				inTrk = true
			} else if t.Name.Local == "trkpt" || t.Name.Local == "rtept" {
				var latStr, lonStr string
				for _, attr := range t.Attr {
					if attr.Name.Local == "lat" {
						latStr = attr.Value
					} else if attr.Name.Local == "lon" {
						lonStr = attr.Value
					}
				}
				lat, errLat := strconv.ParseFloat(latStr, 64)
				lon, errLon := strconv.ParseFloat(lonStr, 64)
				if errLat == nil && errLon == nil {
					currentPoint = &Point{Lat: lat, Lon: lon}
				}
			} else if t.Name.Local == "extensions" && currentPoint != nil {
				inExtensions = true
			}
			stack = append(stack, t.Name)

		case xml.CharData:
			textBuf.Write(t)

		case xml.EndElement:
			text := strings.TrimSpace(textBuf.String())
			textBuf.Reset()
			if len(stack) > 0 {
				stack = stack[:len(stack)-1]
			}
			if inTrk && currentPoint == nil && len(stack) > 0 && stack[len(stack)-1].Local == "trk" {
				if track.Name == "" && t.Name.Local == "name" {
					track.Name = text
				} else if track.Type == "" && t.Name.Local == "type" {
					track.Type = text
				}
			}
			if currentPoint != nil {
				if !inExtensions {
					if t.Name.Local == "ele" && text != "" {
						if v, err := strconv.ParseFloat(text, 64); err == nil {
							currentPoint.Ele = &v
						}
					} else if t.Name.Local == "time" && text != "" {
						if ts, ok := parseISOTime(text); ok {
							currentPoint.Time = &ts
						}
					}
				} else {
					applySensor(t.Name, text, currentPoint)
				}
			}
			if t.Name.Local == "extensions" {
				inExtensions = false
			} else if t.Name.Local == "trkpt" || t.Name.Local == "rtept" {
				if currentPoint != nil {
					track.Points = append(track.Points, *currentPoint)
					currentPoint = nil
				}
			} else if t.Name.Local == "trk" {
				inTrk = false
			}
		}
	}

	if !rootSeen {
		return Track{}, invalidFormat("failed to parse GPX XML")
	}

	return track, nil
}

func parseISOTime(text string) (int64, bool) {
	layouts := []string{time.RFC3339Nano, time.RFC3339}
	for _, layout := range layouts {
		if parsed, err := time.Parse(layout, text); err == nil {
			return parsed.UTC().Unix(), true
		}
	}
	return 0, false
}

func applySensor(name xml.Name, text string, p *Point) {
	if text == "" {
		return
	}
	ns := name.Space
	local := name.Local
	if ns == garminTPX1 || ns == garminTPX2 {
		switch local {
		case "hr":
			if v, err := strconv.ParseInt(text, 10, 64); err == nil {
				p.HR = &v
			}
		case "cad":
			if v, err := strconv.ParseInt(text, 10, 64); err == nil {
				p.Cad = &v
			}
		case "atemp":
			if v, err := strconv.ParseFloat(text, 64); err == nil {
				p.ATemp = &v
			}
		}
	} else if ns == garminPowerNS && local == "PowerInWatts" {
		if v, err := strconv.ParseInt(text, 10, 64); err == nil {
			p.Power = &v
		}
	} else if ns == cluetrustNS {
		switch local {
		case "hr":
			if v, err := strconv.ParseInt(text, 10, 64); err == nil {
				p.HR = &v
			}
		case "cadence":
			if v, err := strconv.ParseInt(text, 10, 64); err == nil {
				p.Cad = &v
			}
		case "temp":
			if v, err := strconv.ParseFloat(text, 64); err == nil {
				p.ATemp = &v
			}
		}
	} else if local == "power" {
		if v, err := strconv.ParseInt(text, 10, 64); err == nil {
			p.Power = &v
		}
	}
}

func (d DeltaCodec) EncodeTrack(track Track, includeSensors bool) ([]byte, uint8) {
	hasEle := false
	hasTime := false
	hasSensors := false

	for _, p := range track.Points {
		if p.Ele != nil {
			hasEle = true
		}
		if p.Time != nil {
			hasTime = true
		}
		if includeSensors && (p.HR != nil || p.Cad != nil || p.Power != nil || p.ATemp != nil) {
			hasSensors = true
		}
	}

	flags := FlagDelta
	if hasEle {
		flags |= FlagEle
	}
	if hasTime {
		flags |= FlagTime
	}
	if hasSensors {
		flags |= FlagSensors
	}

	var buf bytes.Buffer
	encodeString(track.Creator, &buf)
	encodeString(track.Name, &buf)
	encodeString(track.Type, &buf)
	encodeUnsigned(uint64(len(track.Points)), &buf)

	n := len(track.Points)
	lats := make([]int64, n)
	lons := make([]int64, n)
	eles := make([]*int64, n)
	times := make([]*int64, n)
	hrs := make([]*int64, n)
	cads := make([]*int64, n)
	powers := make([]*int64, n)
	atemps := make([]*int64, n)

	for i, p := range track.Points {
		lats[i] = int64(math.Round(p.Lat * latLonScale))
		lons[i] = int64(math.Round(p.Lon * latLonScale))
		if p.Ele != nil {
			v := int64(math.Round(*p.Ele * eleScale))
			eles[i] = &v
		}
		times[i] = p.Time
		hrs[i] = p.HR
		cads[i] = p.Cad
		powers[i] = p.Power
		if p.ATemp != nil {
			v := int64(math.Round(*p.ATemp * tempScale))
			atemps[i] = &v
		}
	}

	encodeRequiredColumn(lats, &buf)
	encodeRequiredColumn(lons, &buf)
	if hasEle {
		encodeOptionalColumn(eles, &buf)
	}
	if hasTime {
		encodeOptionalColumn(times, &buf)
	}
	if hasSensors {
		encodeOptionalColumn(hrs, &buf)
		encodeOptionalColumn(cads, &buf)
		encodeOptionalColumn(powers, &buf)
		encodeOptionalColumn(atemps, &buf)
	}

	return buf.Bytes(), flags
}

func (d DeltaCodec) DecodeTrack(payload []byte, flags uint8) (Track, error) {
	if (flags & FlagDelta) == 0 {
		return Track{}, invalidFormat("missing delta flag in GPXM 2.0 header")
	}

	offset := 0
	creator, err := decodeString(payload, &offset)
	if err != nil {
		return Track{}, err
	}
	name, err := decodeString(payload, &offset)
	if err != nil {
		return Track{}, err
	}
	trackType, err := decodeString(payload, &offset)
	if err != nil {
		return Track{}, err
	}
	countU, err := decodeUnsigned(payload, &offset)
	if err != nil {
		return Track{}, err
	}
	count := int(countU)

	lats, err := decodeRequiredColumn(payload, &offset, count)
	if err != nil {
		return Track{}, err
	}
	lons, err := decodeRequiredColumn(payload, &offset, count)
	if err != nil {
		return Track{}, err
	}

	hasEle := (flags & FlagEle) != 0
	hasTime := (flags & FlagTime) != 0
	hasSensors := (flags & FlagSensors) != 0

	var eles, times, hrs, cads, powers, atemps []*int64
	if hasEle {
		if eles, err = decodeOptionalColumn(payload, &offset, count); err != nil {
			return Track{}, err
		}
	}
	if hasTime {
		if times, err = decodeOptionalColumn(payload, &offset, count); err != nil {
			return Track{}, err
		}
	}
	if hasSensors {
		if hrs, err = decodeOptionalColumn(payload, &offset, count); err != nil {
			return Track{}, err
		}
		if cads, err = decodeOptionalColumn(payload, &offset, count); err != nil {
			return Track{}, err
		}
		if powers, err = decodeOptionalColumn(payload, &offset, count); err != nil {
			return Track{}, err
		}
		if atemps, err = decodeOptionalColumn(payload, &offset, count); err != nil {
			return Track{}, err
		}
	}

	if offset != len(payload) {
		return Track{}, invalidFormat("trailing bytes found in GPXM 2.0 delta payload")
	}

	points := make([]Point, count)
	for i := 0; i < count; i++ {
		p := Point{
			Lat: float64(lats[i]) / latLonScale,
			Lon: float64(lons[i]) / latLonScale,
		}
		if hasEle && eles[i] != nil {
			v := float64(*eles[i]) / eleScale
			p.Ele = &v
		}
		if hasTime {
			p.Time = times[i]
		}
		if hasSensors {
			p.HR = hrs[i]
			p.Cad = cads[i]
			p.Power = powers[i]
			if atemps[i] != nil {
				v := float64(*atemps[i]) / tempScale
				p.ATemp = &v
			}
		}
		points[i] = p
	}

	return Track{
		Creator: creator,
		Name:    name,
		Type:    trackType,
		Points:  points,
	}, nil
}

func (d DeltaCodec) BuildGPXXML(track Track) []byte {
	creator := track.Creator
	if creator == "" {
		creator = "GPXM 2.0"
	}

	hasTPX := false
	hasPower := false
	for _, p := range track.Points {
		if p.HR != nil || p.Cad != nil || p.ATemp != nil {
			hasTPX = true
		}
		if p.Power != nil {
			hasPower = true
		}
	}

	var buf bytes.Buffer
	buf.WriteString("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")
	fmt.Fprintf(&buf, "<gpx version=\"1.1\" creator=\"%s\" xmlns=\"http://www.topografix.com/GPX/1/1\"", escapeXMLAttr(creator))
	if hasTPX {
		buf.WriteString(" xmlns:gpxtpx=\"http://www.garmin.com/xmlschemas/TrackPointExtension/v1\"")
	}
	if hasPower {
		buf.WriteString(" xmlns:pwr=\"http://www.garmin.com/xmlschemas/PowerExtension/v1\"")
	}
	buf.WriteString(">\n  <trk>\n")
	if track.Name != "" {
		fmt.Fprintf(&buf, "    <name>%s</name>\n", escapeXMLText(track.Name))
	}
	if track.Type != "" {
		fmt.Fprintf(&buf, "    <type>%s</type>\n", escapeXMLText(track.Type))
	}
	buf.WriteString("    <trkseg>\n")

	for _, p := range track.Points {
		fmt.Fprintf(&buf, "      <trkpt lat=\"%.7f\" lon=\"%.7f\">\n", p.Lat, p.Lon)
		if p.Ele != nil {
			fmt.Fprintf(&buf, "        <ele>%.1f</ele>\n", *p.Ele)
		}
		if p.Time != nil {
			fmt.Fprintf(&buf, "        <time>%s</time>\n", time.Unix(*p.Time, 0).UTC().Format("2006-01-02T15:04:05Z"))
		}
		pointHasTPX := p.HR != nil || p.Cad != nil || p.ATemp != nil
		if pointHasTPX || p.Power != nil {
			buf.WriteString("        <extensions>\n")
			if pointHasTPX {
				buf.WriteString("          <gpxtpx:TrackPointExtension>\n")
				if p.ATemp != nil {
					fmt.Fprintf(&buf, "            <gpxtpx:atemp>%.1f</gpxtpx:atemp>\n", *p.ATemp)
				}
				if p.HR != nil {
					fmt.Fprintf(&buf, "            <gpxtpx:hr>%d</gpxtpx:hr>\n", *p.HR)
				}
				if p.Cad != nil {
					fmt.Fprintf(&buf, "            <gpxtpx:cad>%d</gpxtpx:cad>\n", *p.Cad)
				}
				buf.WriteString("          </gpxtpx:TrackPointExtension>\n")
			}
			if p.Power != nil {
				fmt.Fprintf(&buf, "          <pwr:PowerInWatts>%d</pwr:PowerInWatts>\n", *p.Power)
			}
			buf.WriteString("        </extensions>\n")
		}
		buf.WriteString("      </trkpt>\n")
	}

	buf.WriteString("    </trkseg>\n  </trk>\n</gpx>\n")
	return buf.Bytes()
}

func encodeRequiredColumn(values []int64, buf *bytes.Buffer) {
	var prev int64
	for _, v := range values {
		encodeSigned(v-prev, buf)
		prev = v
	}
}

func decodeRequiredColumn(data []byte, offset *int, count int) ([]int64, error) {
	values := make([]int64, count)
	var prev int64
	for i := 0; i < count; i++ {
		delta, err := decodeSigned(data, offset)
		if err != nil {
			return nil, err
		}
		cur := prev + delta
		values[i] = cur
		prev = cur
	}
	return values, nil
}

func encodeOptionalColumn(values []*int64, buf *bytes.Buffer) {
	bitmapLen := (len(values) + 7) / 8
	bitmap := make([]byte, bitmapLen)
	for i, v := range values {
		if v != nil {
			bitmap[i>>3] |= 1 << (uint(i) & 7)
		}
	}
	buf.Write(bitmap)
	var prev int64
	for _, v := range values {
		if v == nil {
			continue
		}
		encodeSigned(*v-prev, buf)
		prev = *v
	}
}

func decodeOptionalColumn(data []byte, offset *int, count int) ([]*int64, error) {
	bitmapLen := (count + 7) / 8
	if *offset+bitmapLen > len(data) {
		return nil, invalidFormat("unexpected end of column bitmap")
	}
	bitmap := data[*offset : *offset+bitmapLen]
	*offset += bitmapLen

	values := make([]*int64, count)
	var prev int64
	for i := 0; i < count; i++ {
		if (bitmap[i>>3] & (1 << (uint(i) & 7))) == 0 {
			continue
		}
		delta, err := decodeSigned(data, offset)
		if err != nil {
			return nil, err
		}
		cur := prev + delta
		val := cur
		values[i] = &val
		prev = cur
	}
	return values, nil
}

func escapeXMLText(s string) string {
	var buf bytes.Buffer
	_ = xml.EscapeText(&buf, []byte(s))
	return buf.String()
}

func escapeXMLAttr(s string) string {
	r := strings.NewReplacer(
		"&", "&amp;",
		"<", "&lt;",
		">", "&gt;",
		"\"", "&quot;",
		"'", "&apos;",
	)
	return r.Replace(s)
}