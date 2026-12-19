package gpxm

import (
	"fmt"
	"math"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"time"
)

const (
	Version              = "2.0.0"
	DefaultMaxOutputSize = 67108864
)

type Client struct {
	maxOutputSize int
}

type Bounds struct {
	MinLat float64 `json:"minLat"`
	MaxLat float64 `json:"maxLat"`
	MinLon float64 `json:"minLon"`
	MaxLon float64 `json:"maxLon"`
}

type ElevationStats struct {
	Min  float64 `json:"min"`
	Max  float64 `json:"max"`
	Gain float64 `json:"gain"`
	Loss float64 `json:"loss"`
}

type TimeStats struct {
	Start           string `json:"start"`
	End             string `json:"end"`
	DurationSeconds int64  `json:"durationSeconds"`
}

type SensorStats struct {
	Min int64   `json:"min"`
	Max int64   `json:"max"`
	Avg float64 `json:"avg"`
}

type TrackStats struct {
	Version        byte                   `json:"version"`
	Flags          string                 `json:"flags"`
	OriginalSize   uint32                 `json:"originalSize"`
	CompressedSize uint32                 `json:"compressedSize"`
	TotalSize      uint32                 `json:"totalSize"`
	CRC32          string                 `json:"crc32"`
	Creator        string                 `json:"creator"`
	Name           string                 `json:"name"`
	Type           string                 `json:"type"`
	Points         int                    `json:"points"`
	DistanceKm     float64                `json:"distanceKm"`
	Bounds         *Bounds                `json:"bounds"`
	Elevation      *ElevationStats        `json:"elevation"`
	Time           *TimeStats             `json:"time"`
	Sensors        map[string]SensorStats `json:"sensors"`
}

type VersionInfo struct {
	Name           string   `json:"name"`
	Version        string   `json:"version"`
	Implementation string   `json:"implementation"`
	Runtime        string   `json:"runtime"`
	Formats        []string `json:"formats"`
}

func New(maxOutputSize int) *Client {
	if maxOutputSize <= 0 {
		maxOutputSize = DefaultMaxOutputSize
	}
	return &Client{maxOutputSize: maxOutputSize}
}

func GetVersionInfo() VersionInfo {
	return VersionInfo{
		Name:           "gpxm",
		Version:        Version,
		Implementation: "gpxm-go",
		Runtime:        fmt.Sprintf("Go %s (%s/%s)", runtime.Version(), runtime.GOOS, runtime.GOARCH),
		Formats:        []string{"1.0", "2.0"},
	}
}

func (c *Client) Upgrade(gpxmData []byte, level int, includeSensors bool) ([]byte, error) {
	opts := PreserveOptions()
	opts.IncludeSensors = includeSensors
	return c.UpgradeWithOptions(gpxmData, level, opts)
}

func (c *Client) UpgradeWithOptions(gpxmData []byte, level int, options Options) ([]byte, error) {
	header, payload, err := c.DecodeRaw(gpxmData)
	if err != nil {
		return nil, err
	}
	if header.Version == Version2 {
		return gpxmData, nil
	}
	return c.EncodeV2WithOptions(payload, level, options)
}

func (c *Client) Verify(gpxmData []byte) (Header, error) {
	header, _, err := c.DecodeRaw(gpxmData)
	return header, err
}

func (c *Client) Stats(gpxmData []byte) (TrackStats, error) {
	header, payload, err := c.DecodeRaw(gpxmData)
	if err != nil {
		return TrackStats{}, err
	}

	var track Track
	if header.Version == Version2 {
		track, err = DecodeTrack(payload, header.Flags)
	} else {
		track, err = ParseGPX(payload)
	}
	if err != nil {
		return TrackStats{}, err
	}

	points := track.Points
	count := len(points)

	var distanceMeters float64
	var bounds *Bounds
	var minEle, maxEle, eleGain, eleLoss float64
	var hasEle bool
	var prevEle float64
	var hasPrevEle bool
	var startTime, endTime int64
	var hasTime bool

	buckets := map[string][]int64{
		"hr":    {},
		"cad":   {},
		"power": {},
		"atemp": {},
	}

	for i, pt := range points {
		if bounds == nil {
			bounds = &Bounds{
				MinLat: pt.Lat,
				MaxLat: pt.Lat,
				MinLon: pt.Lon,
				MaxLon: pt.Lon,
			}
		} else {
			bounds.MinLat = math.Min(bounds.MinLat, pt.Lat)
			bounds.MaxLat = math.Max(bounds.MaxLat, pt.Lat)
			bounds.MinLon = math.Min(bounds.MinLon, pt.Lon)
			bounds.MaxLon = math.Max(bounds.MaxLon, pt.Lon)
		}

		if i > 0 {
			prev := points[i-1]
			distanceMeters += haversine(prev.Lat, prev.Lon, pt.Lat, pt.Lon)
		}

		if pt.Ele != nil {
			val := *pt.Ele
			if !hasEle {
				minEle, maxEle = val, val
				hasEle = true
			} else {
				minEle = math.Min(minEle, val)
				maxEle = math.Max(maxEle, val)
			}
			if hasPrevEle {
				diff := val - prevEle
				if diff > 0 {
					eleGain += diff
				} else if diff < 0 {
					eleLoss += math.Abs(diff)
				}
			}
			prevEle = val
			hasPrevEle = true
		}

		if pt.Time != nil {
			ts := *pt.Time
			if !hasTime {
				startTime, endTime = ts, ts
				hasTime = true
			} else {
				if ts < startTime {
					startTime = ts
				}
				if ts > endTime {
					endTime = ts
				}
			}
		}

		if pt.HR != nil {
			buckets["hr"] = append(buckets["hr"], *pt.HR)
		}
		if pt.Cad != nil {
			buckets["cad"] = append(buckets["cad"], *pt.Cad)
		}
		if pt.Power != nil {
			buckets["power"] = append(buckets["power"], *pt.Power)
		}
		if pt.ATemp != nil {
			buckets["atemp"] = append(buckets["atemp"], *pt.ATemp)
		}
	}

	var eleStats *ElevationStats
	if hasEle {
		eleStats = &ElevationStats{
			Min:  math.Round(minEle*100) / 100,
			Max:  math.Round(maxEle*100) / 100,
			Gain: math.Round(eleGain*100) / 100,
			Loss: math.Round(eleLoss*100) / 100,
		}
	}

	var timeStats *TimeStats
	if hasTime {
		dur := endTime - startTime
		if dur < 0 {
			dur = 0
		}
		timeStats = &TimeStats{
			Start:           time.Unix(startTime, 0).UTC().Format(time.RFC3339),
			End:             time.Unix(endTime, 0).UTC().Format(time.RFC3339),
			DurationSeconds: dur,
		}
	}

	sensors := make(map[string]SensorStats)
	for k, vals := range buckets {
		if len(vals) == 0 {
			continue
		}
		minV, maxV := vals[0], vals[0]
		var sum int64
		for _, v := range vals {
			if v < minV {
				minV = v
			}
			if v > maxV {
				maxV = v
			}
			sum += v
		}
		sensors[k] = SensorStats{
			Min: minV,
			Max: maxV,
			Avg: math.Round((float64(sum)/float64(len(vals)))*10) / 10,
		}
	}

	return TrackStats{
		Version:        header.Version,
		Flags:          fmt.Sprintf("0x%02X", header.Flags),
		OriginalSize:   header.OriginalSize,
		CompressedSize: header.CompressedSize,
		TotalSize:      header.CompressedSize + HeaderSize,
		CRC32:          fmt.Sprintf("%08X", header.Checksum),
		Creator:        track.Creator,
		Name:           track.Name,
		Type:           track.Type,
		Points:         count,
		DistanceKm:     math.Round((distanceMeters/1000.0)*1000) / 1000,
		Bounds:         bounds,
		Elevation:      eleStats,
		Time:           timeStats,
		Sensors:        sensors,
	}, nil
}

func (c *Client) EncodeFile(inputPath, outputPath string, level int, options Options) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	encoded, err := c.Encode(data, level, options)
	if err != nil {
		return Header{}, err
	}
	if err := writeFile(outputPath, encoded); err != nil {
		return Header{}, err
	}
	return HeaderFromBinary(encoded)
}

func (c *Client) EncodeV2File(inputPath, outputPath string, level int, includeSensors bool) (Header, error) {
	opts := PreserveOptions()
	opts.IncludeSensors = includeSensors
	return c.EncodeV2FileWithOptions(inputPath, outputPath, level, opts)
}

func (c *Client) EncodeV2FileWithOptions(inputPath, outputPath string, level int, options Options) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	encoded, err := c.EncodeV2WithOptions(data, level, options)
	if err != nil {
		return Header{}, err
	}
	if err := writeFile(outputPath, encoded); err != nil {
		return Header{}, err
	}
	return HeaderFromBinary(encoded)
}

func (c *Client) DecodeFile(inputPath, outputPath string) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	header, err := HeaderFromBinary(data)
	if err != nil {
		return Header{}, err
	}
	decoded, err := c.Decode(data)
	if err != nil {
		return Header{}, err
	}
	if err := writeFile(outputPath, decoded); err != nil {
		return Header{}, err
	}
	return header, nil
}

func (c *Client) InspectFile(inputPath string) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	return HeaderFromBinary(data)
}

func (c *Client) VerifyFile(inputPath string) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	return c.Verify(data)
}

func (c *Client) StatsFile(inputPath string) (TrackStats, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return TrackStats{}, err
	}
	return c.Stats(data)
}

func (c *Client) UpgradeFile(inputPath, outputPath string, level int, includeSensors bool) (Header, error) {
	opts := PreserveOptions()
	opts.IncludeSensors = includeSensors
	return c.UpgradeFileWithOptions(inputPath, outputPath, level, opts)
}

func (c *Client) UpgradeFileWithOptions(inputPath, outputPath string, level int, options Options) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	upgraded, err := c.UpgradeWithOptions(data, level, options)
	if err != nil {
		return Header{}, err
	}
	if err := writeFile(outputPath, upgraded); err != nil {
		return Header{}, err
	}
	return HeaderFromBinary(upgraded)
}

func (c *Client) ExportFile(format, inputPath, outputPath string) error {
	data, err := readFile(inputPath)
	if err != nil {
		return err
	}
	var out string
	switch strings.ToLower(format) {
	case "geojson":
		out, err = c.ToGeoJSON(data)
	case "polyline":
		out, err = c.ToPolyline(data)
	case "csv":
		out, err = c.ToCSV(data)
	default:
		return fmt.Errorf("%w: unsupported export format: %s", ErrInvalidFormat, format)
	}
	if err != nil {
		return err
	}
	return writeFile(outputPath, []byte(out))
}

func readFile(path string) ([]byte, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("%w: failed to read %s: %v", ErrIO, path, err)
	}
	return data, nil
}

func writeFile(path string, data []byte) error {
	dir := filepath.Dir(path)
	if dir != "" && dir != "." {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			return fmt.Errorf("%w: failed to create directory %s: %v", ErrIO, dir, err)
		}
	}
	if err := os.WriteFile(path, data, 0o644); err != nil {
		return fmt.Errorf("%w: failed to write %s: %v", ErrIO, path, err)
	}
	return nil
}

func haversine(lat1, lon1, lat2, lon2 float64) float64 {
	const r = 6371000.0
	p1 := lat1 * math.Pi / 180.0
	p2 := lat2 * math.Pi / 180.0
	dp := (lat2 - lat1) * math.Pi / 180.0
	dl := (lon2 - lon1) * math.Pi / 180.0
	a := math.Sin(dp/2)*math.Sin(dp/2) + math.Cos(p1)*math.Cos(p2)*math.Sin(dl/2)*math.Sin(dl/2)
	return 2 * r * math.Asin(math.Min(1.0, math.Sqrt(a)))
}