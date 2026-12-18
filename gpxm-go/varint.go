package gpxm

import (
	"bytes"
	"unicode/utf8"
)

func encodeZigZag(value int64) uint64 {
	return uint64((value << 1) ^ (value >> 63))
}

func decodeZigZag(value uint64) int64 {
	return int64((value >> 1) ^ uint64(-int64(value&1)))
}

func encodeUnsigned(value uint64, buf *bytes.Buffer) {
	for value >= 0x80 {
		buf.WriteByte(byte((value & 0x7F) | 0x80))
		value >>= 7
	}
	buf.WriteByte(byte(value))
}

func decodeUnsigned(data []byte, offset *int) (uint64, error) {
	var result uint64
	var shift uint

	for {
		if *offset >= len(data) {
			return 0, invalidFormat("unexpected end of varint stream")
		}
		b := data[*offset]
		*offset++
		if shift > 56 {
			return 0, invalidFormat("varint value overflows 64-bit integer")
		}
		result |= uint64(b&0x7F) << shift
		if (b & 0x80) == 0 {
			return result, nil
		}
		shift += 7
	}
}

func encodeSigned(value int64, buf *bytes.Buffer) {
	encodeUnsigned(encodeZigZag(value), buf)
}

func decodeSigned(data []byte, offset *int) (int64, error) {
	u, err := decodeUnsigned(data, offset)
	if err != nil {
		return 0, err
	}
	return decodeZigZag(u), nil
}

func encodeString(value string, buf *bytes.Buffer) {
	encodeUnsigned(uint64(len(value)), buf)
	buf.WriteString(value)
}

func decodeString(data []byte, offset *int) (string, error) {
	length, err := decodeUnsigned(data, offset)
	if err != nil {
		return "", err
	}
	if length > uint64(len(data)-*offset) {
		return "", invalidFormat("unexpected end of string in delta payload")
	}
	raw := data[*offset : *offset+int(length)]
	*offset += int(length)
	if !utf8.Valid(raw) {
		return "", invalidFormat("invalid UTF-8 string in delta payload")
	}
	return string(raw), nil
}