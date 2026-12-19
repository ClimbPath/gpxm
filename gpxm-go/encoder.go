package gpxm

import (
	"bytes"
	"compress/flate"
	"fmt"
	"hash/crc32"
)

const DefaultLevel = 6

func (c *Client) Encode(gpxData []byte, level int, options Options) ([]byte, error) {
	if level < 0 || level > 9 {
		return nil, fmt.Errorf("%w: compression level must be between 0 and 9", ErrInvalidFormat)
	}
	payload := gpxData
	if options.ShouldClean() {
		cleaned, err := cleanGPX(gpxData, options)
		if err != nil {
			return nil, err
		}
		payload = cleaned
	}
	return compressAndPack(payload, level, Version1, DefaultFlags)
}

func (c *Client) EncodeV2(gpxData []byte, level int, includeSensors bool) ([]byte, error) {
	opts := PreserveOptions()
	opts.IncludeSensors = includeSensors
	return c.EncodeV2WithOptions(gpxData, level, opts)
}

func (c *Client) EncodeV2WithOptions(gpxData []byte, level int, options Options) ([]byte, error) {
	if level < 0 || level > 9 {
		return nil, fmt.Errorf("%w: compression level must be between 0 and 9", ErrInvalidFormat)
	}
	track, err := ParseGPX(gpxData)
	if err != nil {
		return nil, err
	}
	payload, flags := EncodeTrack(track, options)
	return compressAndPack(payload, level, Version2, flags)
}

func compressAndPack(payload []byte, level int, version byte, flags byte) ([]byte, error) {
	var compressed bytes.Buffer
	w, err := flate.NewWriter(&compressed, level)
	if err != nil {
		return nil, fmt.Errorf("%w: failed to initialize deflate writer: %v", ErrCompression, err)
	}
	if _, err := w.Write(payload); err != nil {
		_ = w.Close()
		return nil, fmt.Errorf("%w: failed to deflate payload: %v", ErrCompression, err)
	}
	if err := w.Close(); err != nil {
		return nil, fmt.Errorf("%w: failed to finalize deflate stream: %v", ErrCompression, err)
	}

	header := Header{
		Version:        version,
		Flags:          flags,
		OriginalSize:   uint32(len(payload)),
		CompressedSize: uint32(compressed.Len()),
		Checksum:       crc32.ChecksumIEEE(payload),
	}

	headerBytes, err := header.ToBinary()
	if err != nil {
		return nil, err
	}

	out := make([]byte, len(headerBytes)+compressed.Len())
	copy(out, headerBytes)
	copy(out[len(headerBytes):], compressed.Bytes())
	return out, nil
}