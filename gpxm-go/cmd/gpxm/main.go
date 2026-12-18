package main

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"

	"gpxm"
)

func printUsage() {
	fmt.Fprintln(os.Stderr, "Usage:")
	fmt.Fprintln(os.Stderr, "  gpxm encode <input.gpx> [output.gpxm] [options]")
	fmt.Fprintln(os.Stderr, "  gpxm compress <input.gpx> [output.gpxm] [options]")
	fmt.Fprintln(os.Stderr, "  gpxm upgrade <input.gpxm> [output.gpxm] [--with-sensors] [--level <0-9>]")
	fmt.Fprintln(os.Stderr, "  gpxm decode <input.gpxm> <output.gpx>")
	fmt.Fprintln(os.Stderr, "  gpxm export <geojson|polyline|csv> <input.gpxm> [output]")
	fmt.Fprintln(os.Stderr, "  gpxm verify <input.gpxm>")
	fmt.Fprintln(os.Stderr, "  gpxm info <input.gpxm> [--json]")
}

func defaultOutputPath(inputPath, ext string) string {
	dir := filepath.Dir(inputPath)
	base := filepath.Base(inputPath)
	stem := strings.TrimSuffix(base, filepath.Ext(base))
	return filepath.Join(dir, stem+"."+ext)
}

func parseRemoveList(raw string, opts *gpxm.Options) error {
	opts.Clean = true
	for _, item := range strings.Split(strings.ToLower(raw), ",") {
		switch strings.TrimSpace(item) {
		case "":
		case "heart-rate", "hr":
			opts.RemoveHeartRate = true
		case "cadence", "cad":
			opts.RemoveCadence = true
		case "power":
			opts.RemovePower = true
		case "temperature", "temp":
			opts.RemoveTemperature = true
		case "sensors":
			opts.RemoveSensors = true
		case "vendor":
			opts.RemoveVendorMetadata = true
		default:
			return fmt.Errorf("unknown remove target: %s", item)
		}
	}
	return nil
}

func main() {
	if len(os.Args) < 3 {
		printUsage()
		os.Exit(1)
	}

	command := os.Args[1]
	client := gpxm.New(gpxm.DefaultMaxOutputSize)

	var err error
	switch command {
	case "encode", "compress":
		var pos []string
		opts := gpxm.PreserveOptions()
		level := gpxm.DefaultLevel
		version := gpxm.Version1
		withSensors := false

		for i := 2; i < len(os.Args); i++ {
			arg := os.Args[i]
			switch {
			case arg == "--v2":
				version = gpxm.Version2
			case arg == "--version" && i+1 < len(os.Args):
				i++
				v, convErr := strconv.Atoi(os.Args[i])
				if convErr != nil || (v != 1 && v != 2) {
					err = fmt.Errorf("format version must be 1 or 2")
				}
				version = uint8(v)
			case strings.HasPrefix(arg, "--version="):
				v, convErr := strconv.Atoi(arg[10:])
				if convErr != nil || (v != 1 && v != 2) {
					err = fmt.Errorf("format version must be 1 or 2")
				}
				version = uint8(v)
			case arg == "--with-sensors":
				withSensors = true
			case arg == "--preserve":
				opts = gpxm.PreserveOptions()
			case arg == "--clean":
				opts = gpxm.CleanOptions()
			case arg == "--strip-extensions":
				opts = gpxm.StripExtensionsOptions()
			case arg == "--remove" && i+1 < len(os.Args):
				i++
				err = parseRemoveList(os.Args[i], &opts)
			case strings.HasPrefix(arg, "--remove="):
				err = parseRemoveList(arg[9:], &opts)
			case arg == "--level" && i+1 < len(os.Args):
				i++
				level, err = strconv.Atoi(os.Args[i])
			case strings.HasPrefix(arg, "--level="):
				level, err = strconv.Atoi(arg[8:])
			case strings.HasPrefix(arg, "--"):
				err = fmt.Errorf("unknown option: %s", arg)
			default:
				pos = append(pos, arg)
			}
			if err != nil {
				break
			}
		}
		if err == nil && len(pos) < 1 {
			err = fmt.Errorf("missing input GPX file path")
		}
		if err == nil {
			inputPath := pos[0]
			outputPath := defaultOutputPath(inputPath, "gpxm")
			if len(pos) > 1 {
				outputPath = pos[1]
			}
			var header gpxm.Header
			if version == gpxm.Version2 {
				header, err = client.EncodeV2File(inputPath, outputPath, level, withSensors)
			} else {
				header, err = client.EncodeFile(inputPath, outputPath, level, opts)
			}
			if err == nil {
				total := header.CompressedSize + gpxm.HeaderSize
				ratio := 0.0
				if header.OriginalSize > 0 {
					ratio = (float64(header.CompressedSize) / float64(header.OriginalSize)) * 100.0
				}
				fmt.Printf("Encoded v%d: %d bytes -> %d bytes (%.1f%%, flags: 0x%02X, crc32: %08X)\n",
					header.Version, header.OriginalSize, total, ratio, header.Flags, header.Checksum)
			}
		}

	case "upgrade":
		var pos []string
		level := gpxm.DefaultLevel
		withSensors := false
		for i := 2; i < len(os.Args); i++ {
			if os.Args[i] == "--with-sensors" {
				withSensors = true
			} else if os.Args[i] == "--level" && i+1 < len(os.Args) {
				i++
				level, err = strconv.Atoi(os.Args[i])
			} else {
				pos = append(pos, os.Args[i])
			}
		}
		if err == nil && len(pos) < 1 {
			err = fmt.Errorf("missing input GPXM file path")
		}
		if err == nil {
			inputPath := pos[0]
			outputPath := defaultOutputPath(inputPath, "v2.gpxm")
			if len(pos) > 1 {
				outputPath = pos[1]
			}
			var header gpxm.Header
			header, err = client.UpgradeFile(inputPath, outputPath, level, withSensors)
			if err == nil {
				fmt.Printf("Upgraded to v%d: %d bytes -> %d bytes (flags: 0x%02X, crc32: %08X)\n",
					header.Version, header.OriginalSize, header.CompressedSize+gpxm.HeaderSize, header.Flags, header.Checksum)
			}
		}

	case "decode":
		if len(os.Args) < 4 {
			printUsage()
			os.Exit(1)
		}
		var header gpxm.Header
		header, err = client.DecodeFile(os.Args[2], os.Args[3])
		if err == nil {
			fmt.Printf("Decoded v%d -> %s (crc32: %08X)\n", header.Version, os.Args[3], header.Checksum)
		}

	case "export":
		if len(os.Args) < 4 {
			printUsage()
			os.Exit(1)
		}
		format := strings.ToLower(os.Args[2])
		inputPath := os.Args[3]
		ext := format
		if format == "polyline" {
			ext = "txt"
		}
		outputPath := defaultOutputPath(inputPath, ext)
		if len(os.Args) > 4 {
			outputPath = os.Args[4]
		}
		err = client.ExportFile(format, inputPath, outputPath)
		if err == nil {
			fmt.Printf("Exported %s -> %s\n", format, outputPath)
		}

	case "verify":
		var header gpxm.Header
		header, err = client.VerifyFile(os.Args[2])
		if err == nil {
			fmt.Printf("OK (v%d, %d bytes, crc32: %08X)\n",
				header.Version, header.CompressedSize+gpxm.HeaderSize, header.Checksum)
		}

	case "info":
		asJSON := false
		for _, arg := range os.Args[3:] {
			if arg == "--json" {
				asJSON = true
			}
		}
		var header gpxm.Header
		header, err = client.InspectFile(os.Args[2])
		if err == nil {
			if asJSON {
				raw, _ := json.MarshalIndent(map[string]any{
					"version":        header.Version,
					"flags":          fmt.Sprintf("0x%02X", header.Flags),
					"originalSize":   header.OriginalSize,
					"compressedSize": header.CompressedSize,
					"totalSize":      header.CompressedSize + gpxm.HeaderSize,
					"crc32":          fmt.Sprintf("%08X", header.Checksum),
				}, "", "  ")
				fmt.Println(string(raw))
			} else {
				fmt.Printf("Version:         %d\n", header.Version)
				fmt.Printf("Flags:           0x%02X\n", header.Flags)
				fmt.Printf("Original Size:   %d bytes\n", header.OriginalSize)
				fmt.Printf("Compressed Size: %d bytes\n", header.CompressedSize)
				fmt.Printf("Total Size:      %d bytes\n", header.CompressedSize+gpxm.HeaderSize)
				fmt.Printf("CRC-32:          %08X\n", header.Checksum)
			}
		}

	default:
		printUsage()
		os.Exit(1)
	}

	if err != nil {
		fmt.Fprintf(os.Stderr, "Error: %v\n", err)
		os.Exit(1)
	}
}