package main

import (
	"encoding/json"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"

	"gpxm"
)

type parsedFlags struct {
	pos       []string
	version   byte
	level     int
	opts      gpxm.Options
	recursive bool
	overwrite bool
}

func printUsage() {
	fmt.Fprintln(os.Stderr, "Usage:")
	fmt.Fprintln(os.Stderr, "  gpxm encode <input.gpx|dir> [output.gpxm|dir] [options]")
	fmt.Fprintln(os.Stderr, "  gpxm compress <input.gpx|dir> [output.gpxm|dir] [options]")
	fmt.Fprintln(os.Stderr, "  gpxm upgrade <input.gpxm|dir> [output.gpxm|dir] [options]")
	fmt.Fprintln(os.Stderr, "  gpxm decode <input.gpxm|dir> <output.gpx|dir> [--recursive] [--overwrite]")
	fmt.Fprintln(os.Stderr, "  gpxm export <geojson|polyline|csv> <input.gpxm|dir> [output|dir] [--recursive] [--overwrite]")
	fmt.Fprintln(os.Stderr, "  gpxm verify <input.gpxm|dir> [--recursive]")
	fmt.Fprintln(os.Stderr, "  gpxm stats <input.gpxm> [--json]")
	fmt.Fprintln(os.Stderr, "  gpxm info <input.gpxm> [--json]")
	fmt.Fprintln(os.Stderr, "  gpxm version [--json]")
	fmt.Fprintln(os.Stderr, "")
	fmt.Fprintln(os.Stderr, "Options:")
	fmt.Fprintln(os.Stderr, "  --v2 | --version <1|2>   Select GPXM format version")
	fmt.Fprintln(os.Stderr, "  --preserve               Keep all XML data in v1.0")
	fmt.Fprintln(os.Stderr, "  --clean                  Remove sensor extensions")
	fmt.Fprintln(os.Stderr, "  --minimal                Drop sensors, elevation and time")
	fmt.Fprintln(os.Stderr, "  --strip-extensions       Drop all <extensions> blocks")
	fmt.Fprintln(os.Stderr, "  --with-sensors           Keep sensors in v2.0")
	fmt.Fprintln(os.Stderr, "  --no-ele                 Omit elevation column in v2.0")
	fmt.Fprintln(os.Stderr, "  --no-time                Omit timestamp column in v2.0")
	fmt.Fprintln(os.Stderr, "  --remove <list>          Comma list: hr,cad,power,atemp,sensors,vendor,ele,time")
	fmt.Fprintln(os.Stderr, "  --keep-sensors <list>    Comma list: hr,cad,power,atemp")
	fmt.Fprintln(os.Stderr, "  --level <0-9>            DEFLATE compression level")
	fmt.Fprintln(os.Stderr, "  -r, --recursive          Process subdirectories")
	fmt.Fprintln(os.Stderr, "  --overwrite              Overwrite existing output files")
	fmt.Fprintln(os.Stderr, "  --json                   JSON output for info, stats, version")
}

func defaultOutputPath(input, ext string) string {
	trimmed := strings.TrimSuffix(input, filepath.Ext(input))
	return trimmed + "." + strings.TrimPrefix(ext, ".")
}

func collectFiles(dir, ext string, recursive bool) ([]string, error) {
	target := "." + strings.ToLower(strings.TrimPrefix(ext, "."))
	var files []string
	if recursive {
		err := filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
			if err != nil {
				return err
			}
			if !d.IsDir() && strings.ToLower(filepath.Ext(p)) == target {
				files = append(files, p)
			}
			return nil
		})
		if err != nil {
			return nil, err
		}
	} else {
		entries, err := os.ReadDir(dir)
		if err != nil {
			return nil, err
		}
		for _, e := range entries {
			if !e.IsDir() && strings.ToLower(filepath.Ext(e.Name())) == target {
				files = append(files, filepath.Join(dir, e.Name()))
			}
		}
	}
	sort.Strings(files)
	return files, nil
}

func mapBatchOutput(inputFile, inputRoot, outputRoot, newExt string) string {
	rel, err := filepath.Rel(inputRoot, inputFile)
	if err != nil {
		return filepath.Join(outputRoot, defaultOutputPath(filepath.Base(inputFile), newExt))
	}
	return filepath.Join(outputRoot, defaultOutputPath(rel, newExt))
}

func formatSummary(ok, skipped, failed int, inBytes, outBytes int64) string {
	saving := 0.0
	if inBytes > 0 {
		saving = (1.0 - (float64(outBytes) / float64(inBytes))) * 100.0
	}
	return fmt.Sprintf(
		"Done: %d processed, %d skipped, %d failed | %d bytes -> %d bytes (%.1f%% saved)",
		ok, skipped, failed, inBytes, outBytes, saving,
	)
}

func parseEncodingFlags(args []string) (parsedFlags, error) {
	pf := parsedFlags{
		version: gpxm.Version1,
		level:   gpxm.DefaultLevel,
		opts:    gpxm.PreserveOptions(),
	}

	for i := 0; i < len(args); i++ {
		a := args[i]
		switch {
		case a == "--v2":
			pf.version = gpxm.Version2
		case a == "--preserve":
			pf.opts = gpxm.PreserveOptions()
		case a == "--clean":
			pf.opts = gpxm.CleanOptions()
		case a == "--minimal":
			pf.opts = gpxm.MinimalOptions()
		case a == "--strip-extensions":
			pf.opts = gpxm.StripExtensionsOptions()
		case a == "--with-sensors":
			pf.opts.IncludeSensors = true
			pf.opts.RemoveHeartRate = false
			pf.opts.RemoveCadence = false
			pf.opts.RemovePower = false
			pf.opts.RemoveTemperature = false
			pf.opts.RemoveSensors = false
		case a == "--no-ele":
			pf.opts.IncludeEle = false
		case a == "--no-time":
			pf.opts.IncludeTime = false
		case a == "-r" || a == "--recursive":
			pf.recursive = true
		case a == "--overwrite":
			pf.overwrite = true
		case a == "--remove":
			i++
			if i >= len(args) {
				return pf, fmt.Errorf("%w: missing value for --remove", gpxm.ErrInvalidFormat)
			}
			if err := pf.opts.ApplyRemoveList(args[i]); err != nil {
				return pf, err
			}
		case strings.HasPrefix(a, "--remove="):
			if err := pf.opts.ApplyRemoveList(strings.TrimPrefix(a, "--remove=")); err != nil {
				return pf, err
			}
		case a == "--keep-sensors":
			i++
			if i >= len(args) {
				return pf, fmt.Errorf("%w: missing value for --keep-sensors", gpxm.ErrInvalidFormat)
			}
			if err := pf.opts.ApplyKeepSensors(args[i]); err != nil {
				return pf, err
			}
		case strings.HasPrefix(a, "--keep-sensors="):
			if err := pf.opts.ApplyKeepSensors(strings.TrimPrefix(a, "--keep-sensors=")); err != nil {
				return pf, err
			}
		case a == "--version":
			i++
			if i >= len(args) {
				return pf, fmt.Errorf("%w: format version must be 1 or 2", gpxm.ErrInvalidFormat)
			}
			v, err := strconv.Atoi(args[i])
			if err != nil || (v != 1 && v != 2) {
				return pf, fmt.Errorf("%w: format version must be 1 or 2", gpxm.ErrInvalidFormat)
			}
			pf.version = byte(v)
		case strings.HasPrefix(a, "--version="):
			v, err := strconv.Atoi(strings.TrimPrefix(a, "--version="))
			if err != nil || (v != 1 && v != 2) {
				return pf, fmt.Errorf("%w: format version must be 1 or 2", gpxm.ErrInvalidFormat)
			}
			pf.version = byte(v)
		case a == "--level":
			i++
			if i >= len(args) {
				return pf, fmt.Errorf("%w: compression level must be between 0 and 9", gpxm.ErrInvalidFormat)
			}
			lvl, err := strconv.Atoi(args[i])
			if err != nil || lvl < 0 || lvl > 9 {
				return pf, fmt.Errorf("%w: compression level must be between 0 and 9", gpxm.ErrInvalidFormat)
			}
			pf.level = lvl
		case strings.HasPrefix(a, "--level="):
			lvl, err := strconv.Atoi(strings.TrimPrefix(a, "--level="))
			if err != nil || lvl < 0 || lvl > 9 {
				return pf, fmt.Errorf("%w: compression level must be between 0 and 9", gpxm.ErrInvalidFormat)
			}
			pf.level = lvl
		case strings.HasPrefix(a, "-"):
			return pf, fmt.Errorf("%w: unknown option: %s", gpxm.ErrInvalidFormat, a)
		default:
			pf.pos = append(pf.pos, a)
		}
	}
	return pf, nil
}

func containsFlag(args []string, flags ...string) bool {
	for _, a := range args {
		for _, f := range flags {
			if a == f {
				return true
			}
		}
	}
	return false
}

func isDir(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.IsDir()
}

func fileExists(path string) bool {
	_, err := os.Stat(path)
	return err == nil
}

func run() error {
	args := os.Args[1:]
	if len(args) < 1 {
		printUsage()
		os.Exit(1)
	}

	cmd := args[0]
	client := gpxm.New(gpxm.DefaultMaxOutputSize)

	if cmd == "version" || cmd == "--version" || cmd == "-V" {
		info := gpxm.GetVersionInfo()
		if containsFlag(args[1:], "--json") {
			raw, _ := json.MarshalIndent(info, "", "  ")
			fmt.Println(string(raw))
		} else {
			fmt.Printf("%s %s (%s, %s)\n", info.Name, info.Version, info.Implementation, info.Runtime)
			fmt.Printf("Formats: %s\n", strings.Join(info.Formats, ", "))
		}
		return nil
	}

	if len(args) < 2 {
		printUsage()
		os.Exit(1)
	}

	switch cmd {
	case "encode", "compress":
		pf, err := parseEncodingFlags(args[1:])
		if err != nil {
			return err
		}
		if len(pf.pos) == 0 {
			return fmt.Errorf("%w: missing input GPX file or directory", gpxm.ErrInvalidFormat)
		}
		input := pf.pos[0]

		if isDir(input) {
			outRoot := input
			if len(pf.pos) > 1 {
				outRoot = pf.pos[1]
			}
			files, err := collectFiles(input, "gpx", pf.recursive)
			if err != nil {
				return err
			}
			var ok, skipped, failed int
			var inBytes, outBytes int64
			for _, f := range files {
				target := mapBatchOutput(f, input, outRoot, "gpxm")
				if fileExists(target) && !pf.overwrite {
					skipped++
					continue
				}
				inStat, err := os.Stat(f)
				if err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "Failed: %s (%v)\n", f, err)
					continue
				}
				var h gpxm.Header
				if pf.version == gpxm.Version2 {
					h, err = client.EncodeV2FileWithOptions(f, target, pf.level, pf.opts)
				} else {
					h, err = client.EncodeFile(f, target, pf.level, pf.opts)
				}
				if err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "Failed: %s (%v)\n", f, err)
					continue
				}
				inBytes += inStat.Size()
				outBytes += int64(h.CompressedSize + gpxm.HeaderSize)
				ok++
			}
			fmt.Println(formatSummary(ok, skipped, failed, inBytes, outBytes))
			if failed > 0 {
				os.Exit(1)
			}
			return nil
		}

		output := defaultOutputPath(input, "gpxm")
		if len(pf.pos) > 1 {
			output = pf.pos[1]
		}
		if fileExists(output) && !pf.overwrite && len(pf.pos) > 1 {
			fmt.Printf("Skipped existing file: %s\n", output)
			return nil
		}
		inStat, err := os.Stat(input)
		if err != nil {
			return err
		}
		var h gpxm.Header
		if pf.version == gpxm.Version2 {
			h, err = client.EncodeV2FileWithOptions(input, output, pf.level, pf.opts)
		} else {
			h, err = client.EncodeFile(input, output, pf.level, pf.opts)
		}
		if err != nil {
			return err
		}
		total := h.CompressedSize + gpxm.HeaderSize
		ratio := 0.0
		if inStat.Size() > 0 {
			ratio = (float64(total) / float64(inStat.Size())) * 100.0
		}
		fmt.Printf(
			"Encoded v%d: %d bytes -> %d bytes (%.1f%%, flags: 0x%02X, crc32: %08X)\n",
			h.Version, inStat.Size(), total, ratio, h.Flags, h.Checksum,
		)
		return nil

	case "upgrade":
		pf, err := parseEncodingFlags(args[1:])
		if err != nil {
			return err
		}
		if len(pf.pos) == 0 {
			return fmt.Errorf("%w: missing input GPXM file or directory", gpxm.ErrInvalidFormat)
		}
		input := pf.pos[0]

		if isDir(input) {
			outRoot := input
			if len(pf.pos) > 1 {
				outRoot = pf.pos[1]
			}
			files, err := collectFiles(input, "gpxm", pf.recursive)
			if err != nil {
				return err
			}
			var ok, skipped, failed int
			var inBytes, outBytes int64
			for _, f := range files {
				target := defaultOutputPath(f, "v2.gpxm")
				if len(pf.pos) > 1 {
					target = mapBatchOutput(f, input, outRoot, "gpxm")
				}
				if fileExists(target) && !pf.overwrite {
					skipped++
					continue
				}
				inStat, err := os.Stat(f)
				if err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "Failed: %s (%v)\n", f, err)
					continue
				}
				h, err := client.UpgradeFileWithOptions(f, target, pf.level, pf.opts)
				if err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "Failed: %s (%v)\n", f, err)
					continue
				}
				inBytes += inStat.Size()
				outBytes += int64(h.CompressedSize + gpxm.HeaderSize)
				ok++
			}
			fmt.Println(formatSummary(ok, skipped, failed, inBytes, outBytes))
			if failed > 0 {
				os.Exit(1)
			}
			return nil
		}

		output := defaultOutputPath(input, "v2.gpxm")
		if len(pf.pos) > 1 {
			output = pf.pos[1]
		}
		inStat, err := os.Stat(input)
		if err != nil {
			return err
		}
		h, err := client.UpgradeFileWithOptions(input, output, pf.level, pf.opts)
		if err != nil {
			return err
		}
		fmt.Printf(
			"Upgraded to v%d: %d bytes -> %d bytes (flags: 0x%02X, crc32: %08X)\n",
			h.Version, inStat.Size(), h.CompressedSize+gpxm.HeaderSize, h.Flags, h.Checksum,
		)
		return nil

	case "decode":
		recursive := containsFlag(args[1:], "-r", "--recursive")
		overwrite := containsFlag(args[1:], "--overwrite")
		var pos []string
		for _, a := range args[1:] {
			if !strings.HasPrefix(a, "-") {
				pos = append(pos, a)
			}
		}
		if len(pos) < 2 {
			printUsage()
			os.Exit(1)
		}
		input, output := pos[0], pos[1]
		if isDir(input) {
			files, err := collectFiles(input, "gpxm", recursive)
			if err != nil {
				return err
			}
			var ok, skipped, failed int
			var inBytes, outBytes int64
			for _, f := range files {
				target := mapBatchOutput(f, input, output, "gpx")
				if fileExists(target) && !overwrite {
					skipped++
					continue
				}
				inStat, err := os.Stat(f)
				if err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "Failed: %s (%v)\n", f, err)
					continue
				}
				if _, err := client.DecodeFile(f, target); err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "Failed: %s (%v)\n", f, err)
					continue
				}
				outStat, _ := os.Stat(target)
				inBytes += inStat.Size()
				if outStat != nil {
					outBytes += outStat.Size()
				}
				ok++
			}
			fmt.Println(formatSummary(ok, skipped, failed, inBytes, outBytes))
			if failed > 0 {
				os.Exit(1)
			}
			return nil
		}
		h, err := client.DecodeFile(input, output)
		if err != nil {
			return err
		}
		fmt.Printf("Decoded v%d -> %s (crc32: %08X)\n", h.Version, output, h.Checksum)
		return nil

	case "export":
		recursive := containsFlag(args[1:], "-r", "--recursive")
		overwrite := containsFlag(args[1:], "--overwrite")
		var pos []string
		for _, a := range args[1:] {
			if !strings.HasPrefix(a, "-") {
				pos = append(pos, a)
			}
		}
		if len(pos) < 2 {
			printUsage()
			os.Exit(1)
		}
		format := strings.ToLower(pos[0])
		input := pos[1]
		ext := format
		if format == "polyline" {
			ext = "txt"
		}
		if format != "geojson" && format != "polyline" && format != "csv" {
			return fmt.Errorf("%w: unsupported export format: %s", gpxm.ErrInvalidFormat, format)
		}
		if isDir(input) {
			outRoot := input
			if len(pos) > 2 {
				outRoot = pos[2]
			}
			files, err := collectFiles(input, "gpxm", recursive)
			if err != nil {
				return err
			}
			var ok, skipped, failed int
			var inBytes, outBytes int64
			for _, f := range files {
				target := mapBatchOutput(f, input, outRoot, ext)
				if fileExists(target) && !overwrite {
					skipped++
					continue
				}
				inStat, err := os.Stat(f)
				if err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "Failed: %s (%v)\n", f, err)
					continue
				}
				if err := client.ExportFile(format, f, target); err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "Failed: %s (%v)\n", f, err)
					continue
				}
				outStat, _ := os.Stat(target)
				inBytes += inStat.Size()
				if outStat != nil {
					outBytes += outStat.Size()
				}
				ok++
			}
			fmt.Println(formatSummary(ok, skipped, failed, inBytes, outBytes))
			if failed > 0 {
				os.Exit(1)
			}
			return nil
		}
		output := defaultOutputPath(input, ext)
		if len(pos) > 2 {
			output = pos[2]
		}
		if err := client.ExportFile(format, input, output); err != nil {
			return err
		}
		fmt.Printf("Exported %s -> %s\n", format, output)
		return nil

	case "verify":
		recursive := containsFlag(args[1:], "-r", "--recursive")
		input := args[1]
		if isDir(input) {
			files, err := collectFiles(input, "gpxm", recursive)
			if err != nil {
				return err
			}
			var ok, failed int
			for _, f := range files {
				if _, err := client.VerifyFile(f); err != nil {
					failed++
					fmt.Fprintf(os.Stderr, "FAILED: %s (%v)\n", f, err)
				} else {
					ok++
				}
			}
			fmt.Printf("Verified: %d ok, %d failed\n", ok, failed)
			if failed > 0 {
				os.Exit(1)
			}
			return nil
		}
		h, err := client.VerifyFile(input)
		if err != nil {
			return err
		}
		fmt.Printf("OK (v%d, %d bytes, crc32: %08X)\n", h.Version, h.CompressedSize+gpxm.HeaderSize, h.Checksum)
		return nil

	case "stats":
		stats, err := client.StatsFile(args[1])
		if err != nil {
			return err
		}
		if containsFlag(args[2:], "--json") {
			raw, _ := json.MarshalIndent(stats, "", "  ")
			fmt.Println(string(raw))
			return nil
		}
		fmt.Printf("Version:   %d (flags: %s)\n", stats.Version, stats.Flags)
		if stats.Name != "" {
			fmt.Printf("Name:      %s\n", stats.Name)
		}
		if stats.Type != "" {
			fmt.Printf("Type:      %s\n", stats.Type)
		}
		fmt.Printf("Points:    %d\n", stats.Points)
		fmt.Printf("Distance:  %.3f km\n", stats.DistanceKm)
		if stats.Elevation != nil {
			fmt.Printf(
				"Elevation: min %.1f m, max %.1f m, +%.1f m / -%.1f m\n",
				stats.Elevation.Min, stats.Elevation.Max, stats.Elevation.Gain, stats.Elevation.Loss,
			)
		}
		if stats.Time != nil {
			fmt.Printf("Time:      %s -> %s (%d s)\n", stats.Time.Start, stats.Time.End, stats.Time.DurationSeconds)
		}
		if len(stats.Sensors) > 0 {
			keys := make([]string, 0, len(stats.Sensors))
			for k := range stats.Sensors {
				keys = append(keys, k)
			}
			sort.Strings(keys)
			fmt.Printf("Sensors:   %s\n", strings.Join(keys, ", "))
		}
		fmt.Printf("Size:      %d bytes (CRC-32: %s)\n", stats.TotalSize, stats.CRC32)
		return nil

	case "info":
		h, err := client.InspectFile(args[1])
		if err != nil {
			return err
		}
		info := map[string]any{
			"version":        h.Version,
			"flags":          fmt.Sprintf("0x%02X", h.Flags),
			"originalSize":   h.OriginalSize,
			"compressedSize": h.CompressedSize,
			"totalSize":      h.CompressedSize + gpxm.HeaderSize,
			"crc32":          fmt.Sprintf("%08X", h.Checksum),
		}
		if containsFlag(args[2:], "--json") {
			raw, _ := json.MarshalIndent(info, "", "  ")
			fmt.Println(string(raw))
			return nil
		}
		fmt.Printf("Version:         %d\n", h.Version)
		fmt.Printf("Flags:           0x%02X\n", h.Flags)
		fmt.Printf("Original Size:   %d bytes\n", h.OriginalSize)
		fmt.Printf("Compressed Size: %d bytes\n", h.CompressedSize)
		fmt.Printf("Total Size:      %d bytes\n", h.CompressedSize+gpxm.HeaderSize)
		fmt.Printf("CRC-32:          %08X\n", h.Checksum)
		return nil

	default:
		printUsage()
		os.Exit(1)
		return nil
	}
}

func main() {
	if err := run(); err != nil {
		fmt.Fprintf(os.Stderr, "Error: %v\n", err)
		os.Exit(1)
	}
}