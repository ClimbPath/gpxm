package gpxm

import (
	"fmt"
	"os"
	"strings"
)

type GPXM struct {
	encoder  *Encoder
	decoder  *Decoder
	exporter Exporter
}

func New(maxOutputSize uint32) *GPXM {
	return &GPXM{
		encoder: NewEncoder(),
		decoder: NewDecoder(maxOutputSize),
	}
}

func (g *GPXM) Encode(gpxData []byte, level int, opts Options) ([]byte, error) {
	return g.encoder.Encode(gpxData, level, opts)
}

func (g *GPXM) EncodeV2(gpxData []byte, level int, includeSensors bool) ([]byte, error) {
	return g.encoder.EncodeV2(gpxData, level, includeSensors)
}

func (g *GPXM) Decode(gpxmData []byte) ([]byte, error) {
	return g.decoder.Decode(gpxmData)
}

func (g *GPXM) Inspect(gpxmData []byte) (Header, error) {
	return g.decoder.Inspect(gpxmData)
}

func (g *GPXM) Verify(gpxmData []byte) (Header, error) {
	header, _, err := g.decoder.DecodeRaw(gpxmData)
	return header, err
}

func (g *GPXM) Upgrade(gpxmV1Data []byte, level int, includeSensors bool) ([]byte, error) {
	header, payload, err := g.decoder.DecodeRaw(gpxmV1Data)
	if err != nil {
		return nil, err
	}
	if header.Version == Version2 {
		return gpxmV1Data, nil
	}
	return g.encoder.EncodeV2(payload, level, includeSensors)
}

func (g *GPXM) ToGeoJSON(gpxmData []byte) (string, error) {
	track, err := g.decoder.DecodeTrack(gpxmData)
	if err != nil {
		return "", err
	}
	return g.exporter.ToGeoJSON(track)
}

func (g *GPXM) ToPolyline(gpxmData []byte) (string, error) {
	track, err := g.decoder.DecodeTrack(gpxmData)
	if err != nil {
		return "", err
	}
	return g.exporter.ToPolyline(track), nil
}

func (g *GPXM) ToCSV(gpxmData []byte) (string, error) {
	track, err := g.decoder.DecodeTrack(gpxmData)
	if err != nil {
		return "", err
	}
	return g.exporter.ToCSV(track), nil
}

func (g *GPXM) EncodeFile(inputPath, outputPath string, level int, opts Options) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	encoded, err := g.Encode(data, level, opts)
	if err != nil {
		return Header{}, err
	}
	if err := writeFile(outputPath, encoded); err != nil {
		return Header{}, err
	}
	return HeaderFromBinary(encoded)
}

func (g *GPXM) EncodeV2File(inputPath, outputPath string, level int, includeSensors bool) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	encoded, err := g.EncodeV2(data, level, includeSensors)
	if err != nil {
		return Header{}, err
	}
	if err := writeFile(outputPath, encoded); err != nil {
		return Header{}, err
	}
	return HeaderFromBinary(encoded)
}

func (g *GPXM) DecodeFile(inputPath, outputPath string) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	header, err := HeaderFromBinary(data)
	if err != nil {
		return Header{}, err
	}
	decoded, err := g.Decode(data)
	if err != nil {
		return Header{}, err
	}
	if err := writeFile(outputPath, decoded); err != nil {
		return Header{}, err
	}
	return header, nil
}

func (g *GPXM) UpgradeFile(inputPath, outputPath string, level int, includeSensors bool) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	upgraded, err := g.Upgrade(data, level, includeSensors)
	if err != nil {
		return Header{}, err
	}
	if err := writeFile(outputPath, upgraded); err != nil {
		return Header{}, err
	}
	return HeaderFromBinary(upgraded)
}

func (g *GPXM) VerifyFile(inputPath string) (Header, error) {
	data, err := readFile(inputPath)
	if err != nil {
		return Header{}, err
	}
	return g.Verify(data)
}

func (g *GPXM) ExportFile(format, inputPath, outputPath string) error {
	data, err := readFile(inputPath)
	if err != nil {
		return err
	}
	var content string
	switch strings.ToLower(format) {
	case "geojson":
		content, err = g.ToGeoJSON(data)
	case "polyline":
		content, err = g.ToPolyline(data)
	case "csv":
		content, err = g.ToCSV(data)
	default:
		return invalidFormat(fmt.Sprintf("unsupported export format: %s", format))
	}
	if err != nil {
		return err
	}
	return writeFile(outputPath, []byte(content))
}

func (g *GPXM) InspectFile(inputPath string) (Header, error) {
	file, err := os.Open(inputPath)
	if err != nil {
		return Header{}, ioError(fmt.Sprintf("unable to open file: %s", inputPath))
	}
	defer file.Close()
	buf := make([]byte, HeaderSize)
	n, err := file.Read(buf)
	if err != nil || n < HeaderSize {
		return Header{}, invalidFormat("input is shorter than the 18-byte GPXM header")
	}
	return HeaderFromBinary(buf)
}

func readFile(path string) ([]byte, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, ioError(fmt.Sprintf("failed to read file: %s", path))
	}
	return data, nil
}

func writeFile(path string, content []byte) error {
	if err := os.WriteFile(path, content, 0644); err != nil {
		return ioError(fmt.Sprintf("failed to write file: %s", path))
	}
	return nil
}