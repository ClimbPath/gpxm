from pathlib import Path

from .decoder import DEFAULT_MAX_OUTPUT_SIZE, Decoder
from .encoder import DEFAULT_LEVEL, Encoder
from .exceptions import IOErrorGPXM
from .header import HEADER_SIZE, Header
from .options import Options


class GPXM:
    def __init__(
        self,
        encoder: Encoder | None = None,
        decoder: Decoder | None = None,
        max_output_size: int = DEFAULT_MAX_OUTPUT_SIZE,
    ) -> None:
        self.encoder = encoder if encoder is not None else Encoder()
        self.decoder = decoder if decoder is not None else Decoder(max_output_size=max_output_size)

    def encode(
        self,
        gpx_data: bytes | str,
        level: int = DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> bytes:
        return self.encoder.encode(gpx_data, level, options)

    def decode(self, gpxm_data: bytes) -> bytes:
        return self.decoder.decode(gpxm_data)

    def decode_text(self, gpxm_data: bytes) -> str:
        return self.decoder.decode(gpxm_data).decode("utf-8", errors="strict")

    def inspect(self, gpxm_data: bytes) -> Header:
        return self.decoder.inspect(gpxm_data)

    def encode_file(
        self,
        input_path: str | Path,
        output_path: str | Path,
        level: int = DEFAULT_LEVEL,
        options: Options | None = None,
    ) -> Header:
        data = self._read_file(Path(input_path))
        encoded = self.encoder.encode(data, level, options)
        self._write_file(Path(output_path), encoded)
        return Header.from_binary(encoded)

    def decode_file(self, input_path: str | Path, output_path: str | Path) -> Header:
        data = self._read_file(Path(input_path))
        header = Header.from_binary(data)
        decoded = self.decoder.decode(data)
        self._write_file(Path(output_path), decoded)
        return header

    def inspect_file(self, input_path: str | Path) -> Header:
        path = Path(input_path)
        try:
            with path.open("rb") as handle:
                header_bytes = handle.read(HEADER_SIZE)
        except OSError as exc:
            raise IOErrorGPXM(f"Unable to read header from file: {path}") from exc
        return Header.from_binary(header_bytes)

    def _read_file(self, path: Path) -> bytes:
        if not path.is_file():
            raise IOErrorGPXM(f"File does not exist: {path}")
        try:
            return path.read_bytes()
        except OSError as exc:
            raise IOErrorGPXM(f"Failed to read file: {path}") from exc

    def _write_file(self, path: Path, content: bytes) -> None:
        try:
            path.write_bytes(content)
        except OSError as exc:
            raise IOErrorGPXM(f"Failed to write file: {path}") from exc