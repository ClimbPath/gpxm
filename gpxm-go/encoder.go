package gpxm

import (
	"bytes"
	"compress/flate"
)

const DefaultLevel = 6

type Encoder struct {
	cleaner    Cleaner
	deltaCodec DeltaCodec
}

func NewEncoder() *Encoder {
	return &Encoder{}
}

func (e *Encoder) Encode(gpxData []byte, level int, opts Options) ([]byte, error) {
	if level < 0 || level > 9 {
		return nil, invalidFormat("compression level must be between 0 and 9")
	}
	payloadInput := gpxData
	if opts.ShouldClean() {
		cleaned, err := e.cleaner.Clean(gpxData, opts)
		if err != nil {
			return nil, err
		}
		payloadInput = cleaned
	}
	return e.compressAndPack(payloadInput, level, Version1, DefaultFlags)
}

func (e *Encoder) EncodeV2(gpxData []byte, level int, includeSensors bool) ([]byte, error) {
	if level < 0 || level > 9 {
		return nil, invalidFormat("compression level must be between 0 and 9")
	}
	track, err := e.deltaCodec.ParseGPX(gpxData)
	if err != nil {
		return nil, err
	}
	deltaPayload, flags := e.deltaCodec.EncodeTrack(track, includeSensors)
	return e.compressAndPack(deltaPayload, level, Version2, flags)
}

func (e *Encoder) compressAndPack(payloadInput []byte, level int, version, flags uint8) ([]byte, error) {
	if uint64(len(payloadInput)) > MaxUint32Value {
		return nil, invalidFormat("input data exceeds maximum supported size")
	}
	var compressed bytes.Buffer
	writer, err := flate.NewWriter(&compressed, level)
	if err != nil {
		return nil, compressionError("failed to initialize deflate writer")
	}
	if _, err := writer.Write(payloadInput); err != nil {
		_ = writer.Close()
		return nil, compressionError("failed to deflate payload data")
	}
	if err := writer.Close(); err != nil {
		return nil, compressionError("failed to finalize deflate stream")
	}
	if uint64(compressed.Len()) > MaxUint32Value {
		return nil, invalidFormat("compressed payload exceeds maximum supported size")
	}

	checksum := CRC32(payloadInput)
	header, err := NewHeader(uint32(len(payloadInput)), uint32(compressed.Len()), checksum, version, flags)
	if err != nil {
		return nil, err
	}

	out := make([]byte, HeaderSize+compressed.Len())
	copy(out[0:HeaderSize], header.ToBinary())
	copy(out[HeaderSize:], compressed.Bytes())
	return out, nil
}