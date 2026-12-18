package gpxm

import (
	"bytes"
	"compress/flate"
	"io"
)

const DefaultMaxOutputSize = uint32(67108864)

type Decoder struct {
	MaxOutputSize uint32
	deltaCodec    DeltaCodec
}

func NewDecoder(maxOutputSize uint32) *Decoder {
	if maxOutputSize == 0 {
		maxOutputSize = DefaultMaxOutputSize
	}
	return &Decoder{MaxOutputSize: maxOutputSize}
}

func (d *Decoder) Inspect(gpxmData []byte) (Header, error) {
	return HeaderFromBinary(gpxmData)
}

func (d *Decoder) DecodeRaw(gpxmData []byte) (Header, []byte, error) {
	header, err := HeaderFromBinary(gpxmData)
	if err != nil {
		return Header{}, nil, err
	}
	if header.OriginalSize > d.MaxOutputSize {
		return Header{}, nil, invalidFormat("declared original size exceeds configured maximum output limit")
	}
	if uint64(len(gpxmData)-HeaderSize) != uint64(header.CompressedSize) {
		return Header{}, nil, invalidFormat("payload length does not match header compressed size")
	}

	payload := gpxmData[HeaderSize : HeaderSize+int(header.CompressedSize)]
	reader := flate.NewReader(bytes.NewReader(payload))
	defer reader.Close()

	limited := io.LimitReader(reader, int64(header.OriginalSize)+1)
	decompressed, err := io.ReadAll(limited)
	if err != nil {
		return Header{}, nil, compressionError("failed to inflate GPXM payload")
	}
	if uint64(len(decompressed)) != uint64(header.OriginalSize) {
		return Header{}, nil, invalidFormat("decompressed size does not match header original size")
	}
	if CRC32(decompressed) != header.Checksum {
		return Header{}, nil, invalidFormat("CRC-32 checksum mismatch")
	}
	return header, decompressed, nil
}

func (d *Decoder) Decode(gpxmData []byte) ([]byte, error) {
	header, payload, err := d.DecodeRaw(gpxmData)
	if err != nil {
		return nil, err
	}
	if header.Version == Version1 {
		return payload, nil
	}
	track, err := d.deltaCodec.DecodeTrack(payload, header.Flags)
	if err != nil {
		return nil, err
	}
	return d.deltaCodec.BuildGPXXML(track), nil
}

func (d *Decoder) DecodeTrack(gpxmData []byte) (Track, error) {
	header, payload, err := d.DecodeRaw(gpxmData)
	if err != nil {
		return Track{}, err
	}
	if header.Version == Version2 {
		return d.deltaCodec.DecodeTrack(payload, header.Flags)
	}
	return d.deltaCodec.ParseGPX(payload)
}