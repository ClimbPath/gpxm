package gpxm

import "errors"

var (
	ErrInvalidFormat = errors.New("invalid GPXM format")
	ErrCompression   = errors.New("compression error")
	ErrIO            = errors.New("io error")
)

type Error struct {
	Kind    error
	Message string
}

func (e *Error) Error() string {
	return e.Message
}

func (e *Error) Unwrap() error {
	return e.Kind
}

func invalidFormat(msg string) error {
	return &Error{Kind: ErrInvalidFormat, Message: msg}
}

func compressionError(msg string) error {
	return &Error{Kind: ErrCompression, Message: msg}
}

func ioError(msg string) error {
	return &Error{Kind: ErrIO, Message: msg}
}