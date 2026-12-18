package gpxm

import (
	"encoding/binary"
	"fmt"
)

const (
	HeaderMagic    = "GPXM"
	Version1       = uint8(0x01)
	Version2       = uint8(0x02)
	DefaultFlags   = uint8(0x00)
	FlagDelta      = uint8(0x01)
	FlagEle        = uint8(0x02)
	FlagTime       = uint8(0x04)
	FlagSensors    = uint8(0x08)
	HeaderSize     = 18
	MaxUint32Value = uint64(4294967295)
)

type Header struct {
	OriginalSize   uint32
	CompressedSize uint32
	Checksum       uint32
	Version        uint8
	Flags          uint8
}

func NewHeader(originalSize, compressedSize, checksum uint32, version, flags uint8) (Header, error) {
	if version != Version1 && version != Version2 {
		return Header{}, invalidFormat(fmt.Sprintf("unsupported GPXM version: %d", version))
	}
	if version == Version1 && flags != 0 {
		return Header{}, invalidFormat(fmt.Sprintf("unsupported GPXM flags for version 1: 0x%02X", flags))
	}
	if version == Version2 && (flags&^0x0F) != 0 {
		return Header{}, invalidFormat(fmt.Sprintf("unsupported GPXM flags for version 2: 0x%02X", flags))
	}
	return Header{
		OriginalSize:   originalSize,
		CompressedSize: compressedSize,
		Checksum:       checksum,
		Version:        version,
		Flags:          flags,
	}, nil
}

func (h Header) ToBinary() []byte {
	buf := make([]byte, HeaderSize)
	copy(buf[0:4], HeaderMagic)
	buf[4] = h.Version
	buf[5] = h.Flags
	binary.BigEndian.PutUint32(buf[6:10], h.OriginalSize)
	binary.BigEndian.PutUint32(buf[10:14], h.CompressedSize)
	binary.BigEndian.PutUint32(buf[14:18], h.Checksum)
	return buf
}

func HeaderFromBinary(data []byte) (Header, error) {
	if len(data) < HeaderSize {
		return Header{}, invalidFormat("input is shorter than the 18-byte GPXM header")
	}
	if string(data[0:4]) != HeaderMagic {
		return Header{}, invalidFormat("invalid GPXM magic bytes")
	}
	version := data[4]
	flags := data[5]
	originalSize := binary.BigEndian.Uint32(data[6:10])
	compressedSize := binary.BigEndian.Uint32(data[10:14])
	checksum := binary.BigEndian.Uint32(data[14:18])
	return NewHeader(originalSize, compressedSize, checksum, version, flags)
}