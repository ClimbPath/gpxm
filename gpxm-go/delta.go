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
	coordScale = 10000000
	eleScale   = 100
)

type TrackPoint struct {
	Lat   float64
	Lon   float64
	Ele   *float64
	Time  *int64
	HR    *int64
	Cad   *int64
	Power *int64
	ATemp *int64
}

type Track struct {
	Creator string
	Name    string
	Type    string
	Points  []TrackPoint
}

func deltaWriteUvarint(buf *bytes.Buffer, value uint64) {
	for value >= 0x80 {
		buf.WriteByte(byte(value&0x7f) | 0x80)
		value >>= 7
	}
	buf.WriteByte(byte(value))
}

func deltaReadUvarint(data []byte, offset *int) (uint64, error) {
	var result uint64
	var shift uint
	for {
		if *offset >= len(data) || shift >= 64 {
			return 0, fmt.Errorf("%w: malformed varint in GPXM payload", ErrInvalidFormat)
		}
		b := data[*offset]
		*offset++
		result |= uint64(b&0x7f) << shift
		if b&0x80 == 0 {
			return result, nil
		}
		shift += 7
	}
}

func deltaWriteSvarint(buf *bytes.Buffer, value int64) {
	zigzag := uint64((value << 1) ^ (value >> 63))
	deltaWriteUvarint(buf, zigzag)
}

func deltaReadSvarint(data []byte, offset *int) (int64, error) {
	u, err := deltaReadUvarint(data, offset)
	if err != nil {
		return 0, err
	}
	return int64((u >> 1) ^ uint64(-int64(u&1))), nil
}

func deltaWriteString(buf *bytes.Buffer, s string) {
	deltaWriteUvarint(buf, uint64(len(s)))
	buf.WriteString(s)
}

func deltaReadString(data []byte, offset *int) (string, error) {
	n, err := deltaReadUvarint(data, offset)
	if err != nil {
		return "", err
	}
	if uint64(*offset)+n > uint64(len(data)) {
		return "", fmt.Errorf("%w: unexpected end of payload reading string", ErrInvalidFormat)
	}
	s := string(data[*offset : *offset+int(n)])
	*offset += int(n)
	return s, nil
}

func writeDeltaFloatCol(buf *bytes.Buffer, points []TrackPoint, get func(TrackPoint) float64, scale float64) {
	var prev int64
	for _, p := range points {
		scaled := int64(math.Round(get(p) * scale))
		deltaWriteSvarint(buf, scaled-prev)
		prev = scaled
	}
}

func readDeltaFloatCol(data []byte, offset *int, count int, scale float64) ([]float64, error) {
	out := make([]float64, count)
	var prev int64
	for i := 0; i < count; i++ {
		d, err := deltaReadSvarint(data, offset)
		if err != nil {
			return nil, err
		}
		val := prev + d
		prev = val
		out[i] = float64(val) / scale
	}
	return out, nil
}

func writeOptionalFloatCol(buf *bytes.Buffer, points []TrackPoint, get func(TrackPoint) *float64, scale float64) {
	bitmap := make([]byte, (len(points)+7)/8)
	var deltas bytes.Buffer
	var prev int64
	for i, p := range points {
		v := get(p)
		if v == nil {
			continue
		}
		bitmap[i>>3] |= 1 << (uint(i) & 7)
		scaled := int64(math.Round(*v * scale))
		deltaWriteSvarint(&deltas, scaled-prev)
		prev = scaled
	}
	buf.Write(bitmap)
	buf.Write(deltas.Bytes())
}

func readOptionalFloatCol(data []byte, offset *int, count int, scale float64) ([]*float64, error) {
	bitmapLen := (count + 7) / 8
	if *offset+bitmapLen > len(data) {
		return nil, fmt.Errorf("%w: unexpected end of payload reading presence bitmap", ErrInvalidFormat)
	}
	bitmap := data[*offset : *offset+bitmapLen]
	*offset += bitmapLen

	out := make([]*float64, count)
	var prev int64
	for i := 0; i < count; i++ {
		if bitmap[i>>3]&(1<<(uint(i)&7)) == 0 {
			continue
		}
		d, err := deltaReadSvarint(data, offset)
		if err != nil {
			return nil, err
		}
		val := prev + d
		prev = val
		f := float64(val) / scale
		out[i] = &f
	}
	return out, nil
}

func writeOptionalIntCol(buf *bytes.Buffer, points []TrackPoint, get func(TrackPoint) *int64) {
	bitmap := make([]byte, (len(points)+7)/8)
	var deltas bytes.Buffer
	var prev int64
	for i, p := range points {
		v := get(p)
		if v == nil {
			continue
		}
		bitmap[i>>3] |= 1 << (uint(i) & 7)
		deltaWriteSvarint(&deltas, *v-prev)
		prev = *v
	}
	buf.Write(bitmap)
	buf.Write(deltas.Bytes())
}

func readOptionalIntCol(data []byte, offset *int, count int) ([]*int64, error) {
	bitmapLen := (count + 7) / 8
	if *offset+bitmapLen > len(data) {
		return nil, fmt.Errorf("%w: unexpected end of payload reading presence bitmap", ErrInvalidFormat)
	}
	bitmap := data[*offset : *offset+bitmapLen]
	*offset += bitmapLen

	out := make([]*int64, count)
	var prev int64
	for i := 0; i < count; i++ {
		if bitmap[i>>3]&(1<<(uint(i)&7)) == 0 {
			continue
		}
		d, err := deltaReadSvarint(data, offset)
		if err != nil {
			return nil, err
		}
		val := prev + d
		prev = val
		c := val
		out[i] = &c
	}
	return out, nil
}

func EncodeTrack(track Track, opts Options) ([]byte, byte) {
	points := track.Points
	count := len(points)

	hasEle := false
	hasTime := false
	hasHR := false
	hasCad := false
	hasPower := false
	hasATemp := false

	keepHR := opts.IncludeSensors && !opts.StripExtensions && !opts.RemoveHeartRate
	keepCad := opts.IncludeSensors && !opts.StripExtensions && !opts.RemoveCadence
	keepPower := opts.IncludeSensors && !opts.StripExtensions && !opts.RemovePower
	keepATemp := opts.IncludeSensors && !opts.StripExtensions && !opts.RemoveTemperature

	for _, p := range points {
		if opts.IncludeEle && p.Ele != nil {
			hasEle = true
		}
		if opts.IncludeTime && p.Time != nil {
			hasTime = true
		}
		if keepHR && p.HR != nil {
			hasHR = true
		}
		if keepCad && p.Cad != nil {
			hasCad = true
		}
		if keepPower && p.Power != nil {
			hasPower = true
		}
		if keepATemp && p.ATemp != nil {
			hasATemp = true
		}
	}

	hasSensors := hasHR || hasCad || hasPower || hasATemp

	var flags byte = FlagDelta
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
	deltaWriteUvarint(&buf, uint64(count))
	deltaWriteString(&buf, track.Creator)
	deltaWriteString(&buf, track.Name)
	deltaWriteString(&buf, track.Type)

	writeDeltaFloatCol(&buf, points, func(p TrackPoint) float64 { return p.Lat }, coordScale)
	writeDeltaFloatCol(&buf, points, func(p TrackPoint) float64 { return p.Lon }, coordScale)

	if hasEle {
		writeOptionalFloatCol(&buf, points, func(p TrackPoint) *float64 { return p.Ele }, eleScale)
	}
	if hasTime {
		writeOptionalIntCol(&buf, points, func(p TrackPoint) *int64 { return p.Time })
	}
	if hasSensors {
		writeOptionalIntCol(&buf, points, func(p TrackPoint) *int64 {
			if !hasHR {
				return nil
			}
			return p.HR
		})
		writeOptionalIntCol(&buf, points, func(p TrackPoint) *int64 {
			if !hasCad {
				return nil
			}
			return p.Cad
		})
		writeOptionalIntCol(&buf, points, func(p TrackPoint) *int64 {
			if !hasPower {
				return nil
			}
			return p.Power
		})
		writeOptionalIntCol(&buf, points, func(p TrackPoint) *int64 {
			if !hasATemp {
				return nil
			}
			return p.ATemp
		})
	}

	return buf.Bytes(), flags
}

func DecodeTrack(payload []byte, flags byte) (Track, error) {
	offset := 0
	countU64, err := deltaReadUvarint(payload, &offset)
	if err != nil {
		return Track{}, err
	}
	count := int(countU64)

	creator, err := deltaReadString(payload, &offset)
	if err != nil {
		return Track{}, err
	}
	name, err := deltaReadString(payload, &offset)
	if err != nil {
		return Track{}, err
	}
	trackType, err := deltaReadString(payload, &offset)
	if err != nil {
		return Track{}, err
	}

	lats, err := readDeltaFloatCol(payload, &offset, count, coordScale)
	if err != nil {
		return Track{}, err
	}
	lons, err := readDeltaFloatCol(payload, &offset, count, coordScale)
	if err != nil {
		return Track{}, err
	}

	var eles []*float64
	if flags&FlagEle != 0 {
		eles, err = readOptionalFloatCol(payload, &offset, count, eleScale)
		if err != nil {
			return Track{}, err
		}
	}

	var times []*int64
	if flags&FlagTime != 0 {
		times, err = readOptionalIntCol(payload, &offset, count)
		if err != nil {
			return Track{}, err
		}
	}

	var hrs, cads, powers, atemps []*int64
	if flags&FlagSensors != 0 {
		hrs, err = readOptionalIntCol(payload, &offset, count)
		if err != nil {
			return Track{}, err
		}
		cads, err = readOptionalIntCol(payload, &offset, count)
		if err != nil {
			return Track{}, err
		}
		powers, err = readOptionalIntCol(payload, &offset, count)
		if err != nil {
			return Track{}, err
		}
		atemps, err = readOptionalIntCol(payload, &offset, count)
		if err != nil {
			return Track{}, err
		}
	}

	if offset != len(payload) {
		return Track{}, fmt.Errorf("%w: trailing bytes detected in GPXM v2 payload", ErrInvalidFormat)
	}

	points := make([]TrackPoint, count)
	for i := 0; i < count; i++ {
		pt := TrackPoint{
			Lat: lats[i],
			Lon: lons[i],
		}
		if eles != nil {
			pt.Ele = eles[i]
		}
		if times != nil {
			pt.Time = times[i]
		}
		if hrs != nil {
			pt.HR = hrs[i]
			pt.Cad = cads[i]
			pt.Power = powers[i]
			pt.ATemp = atemps[i]
		}
		points[i] = pt
	}

	return Track{
		Creator: creator,
		Name:    name,
		Type:    trackType,
		Points:  points,
	}, nil
}

func ParseGPX(data []byte) (Track, error) {
	dec := xml.NewDecoder(bytes.NewReader(data))
	var track Track
	var sawRoot bool
	var inTrk bool
	var inTrkSeg bool
	var inTrkPt bool
	var inExt bool
	var currentPt TrackPoint
	var currentTag string
	var textBuf strings.Builder

	for {
		tok, err := dec.Token()
		if err == io.EOF {
			break
		}
		if err != nil {
			return Track{}, fmt.Errorf("%w: failed to parse GPX XML: %v", ErrInvalidFormat, err)
		}

		switch t := tok.(type) {
		case xml.StartElement:
			local := strings.ToLower(t.Name.Local)
			if !sawRoot {
				if local != "gpx" {
					return Track{}, fmt.Errorf("%w: root XML element must be <gpx>", ErrInvalidFormat)
				}
				sawRoot = true
				for _, attr := range t.Attr {
					if strings.ToLower(attr.Name.Local) == "creator" {
						track.Creator = attr.Value
					}
				}
				continue
			}

			switch local {
			case "trk":
				inTrk = true
			case "trkseg":
				inTrkSeg = true
			case "trkpt":
				inTrkPt = true
				currentPt = TrackPoint{}
				for _, attr := range t.Attr {
					switch strings.ToLower(attr.Name.Local) {
					case "lat":
						v, err := strconv.ParseFloat(strings.TrimSpace(attr.Value), 64)
						if err != nil {
							return Track{}, fmt.Errorf("%w: invalid lat attribute", ErrInvalidFormat)
						}
						currentPt.Lat = v
					case "lon":
						v, err := strconv.ParseFloat(strings.TrimSpace(attr.Value), 64)
						if err != nil {
							return Track{}, fmt.Errorf("%w: invalid lon attribute", ErrInvalidFormat)
						}
						currentPt.Lon = v
					}
				}
			case "extensions":
				if inTrkPt {
					inExt = true
				}
			default:
				currentTag = local
				textBuf.Reset()
			}

		case xml.CharData:
			if currentTag != "" {
				textBuf.Write(t)
			}

		case xml.EndElement:
			local := strings.ToLower(t.Name.Local)
			val := strings.TrimSpace(textBuf.String())

			if inTrkPt && local == currentTag && val != "" {
				switch {
				case !inExt && local == "ele":
					if v, err := strconv.ParseFloat(val, 64); err == nil {
						currentPt.Ele = &v
					}
				case !inExt && local == "time":
					if ts, err := time.Parse(time.RFC3339, val); err == nil {
						unix := ts.UTC().Unix()
						currentPt.Time = &unix
					} else if ts, err := time.Parse(time.RFC3339Nano, val); err == nil {
						unix := ts.UTC().Unix()
						currentPt.Time = &unix
					}
				case inExt && local == "hr":
					if v, err := strconv.ParseFloat(val, 64); err == nil {
						iv := int64(math.Round(v))
						currentPt.HR = &iv
					}
				case inExt && (local == "cad" || local == "cadence"):
					if v, err := strconv.ParseFloat(val, 64); err == nil {
						iv := int64(math.Round(v))
						currentPt.Cad = &iv
					}
				case inExt && (local == "power" || local == "powerinwatts"):
					if v, err := strconv.ParseFloat(val, 64); err == nil {
						iv := int64(math.Round(v))
						currentPt.Power = &iv
					}
				case inExt && (local == "atemp" || local == "temp"):
					if v, err := strconv.ParseFloat(val, 64); err == nil {
						iv := int64(math.Round(v))
						currentPt.ATemp = &iv
					}
				}
			} else if inTrk && !inTrkSeg && !inTrkPt && local == currentTag && val != "" {
				if local == "name" && track.Name == "" {
					track.Name = val
				} else if local == "type" && track.Type == "" {
					track.Type = val
				}
			}

			switch local {
			case "extensions":
				inExt = false
			case "trkpt":
				if inTrkPt {
					track.Points = append(track.Points, currentPt)
					inTrkPt = false
					inExt = false
				}
			case "trkseg":
				inTrkSeg = false
			case "trk":
				inTrk = false
			}
			if local == currentTag {
				currentTag = ""
				textBuf.Reset()
			}
		}
	}

	if !sawRoot {
		return Track{}, fmt.Errorf("%w: empty GPX XML document", ErrInvalidFormat)
	}
	return track, nil
}

func BuildGPXXML(track Track) []byte {
	var buf strings.Builder
	creator := track.Creator
	if creator == "" {
		creator = "GPXM"
	}

	buf.WriteString("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")
	buf.WriteString("<gpx version=\"1.1\" creator=\"")
	_ = xml.EscapeText(&buf, []byte(creator))
	buf.WriteString("\" xmlns=\"http://www.topografix.com/GPX/1/1\" xmlns:gpxtpx=\"http://www.garmin.com/xmlschemas/TrackPointExtension/v1\">\n")
	buf.WriteString("  <trk>\n")
	if track.Name != "" {
		buf.WriteString("    <name>")
		_ = xml.EscapeText(&buf, []byte(track.Name))
		buf.WriteString("</name>\n")
	}
	if track.Type != "" {
		buf.WriteString("    <type>")
		_ = xml.EscapeText(&buf, []byte(track.Type))
		buf.WriteString("</type>\n")
	}
	buf.WriteString("    <trkseg>\n")

	for _, pt := range track.Points {
		hasSensors := pt.HR != nil || pt.Cad != nil || pt.Power != nil || pt.ATemp != nil
		if pt.Ele == nil && pt.Time == nil && !hasSensors {
			fmt.Fprintf(&buf, "      <trkpt lat=\"%.7f\" lon=\"%.7f\"/>\n", pt.Lat, pt.Lon)
			continue
		}

		fmt.Fprintf(&buf, "      <trkpt lat=\"%.7f\" lon=\"%.7f\">\n", pt.Lat, pt.Lon)
		if pt.Ele != nil {
			eleStr := strings.TrimRight(strings.TrimRight(fmt.Sprintf("%.2f", *pt.Ele), "0"), ".")
			fmt.Fprintf(&buf, "        <ele>%s</ele>\n", eleStr)
		}
		if pt.Time != nil {
			fmt.Fprintf(&buf, "        <time>%s</time>\n", time.Unix(*pt.Time, 0).UTC().Format(time.RFC3339))
		}
		if hasSensors {
			buf.WriteString("        <extensions>\n")
			if pt.Power != nil {
				fmt.Fprintf(&buf, "          <power>%d</power>\n", *pt.Power)
			}
			if pt.HR != nil || pt.Cad != nil || pt.ATemp != nil {
				buf.WriteString("          <gpxtpx:TrackPointExtension>\n")
				if pt.HR != nil {
					fmt.Fprintf(&buf, "            <gpxtpx:hr>%d</gpxtpx:hr>\n", *pt.HR)
				}
				if pt.Cad != nil {
					fmt.Fprintf(&buf, "            <gpxtpx:cad>%d</gpxtpx:cad>\n", *pt.Cad)
				}
				if pt.ATemp != nil {
					fmt.Fprintf(&buf, "            <gpxtpx:atemp>%d</gpxtpx:atemp>\n", *pt.ATemp)
				}
				buf.WriteString("          </gpxtpx:TrackPointExtension>\n")
			}
			buf.WriteString("        </extensions>\n")
		}
		buf.WriteString("      </trkpt>\n")
	}

	buf.WriteString("    </trkseg>\n  </trk>\n</gpx>\n")
	return []byte(buf.String())
}