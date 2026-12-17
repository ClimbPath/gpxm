class GPXMError(Exception):
    pass


class InvalidFormatError(GPXMError):
    pass


class CompressionError(GPXMError):
    pass


class IOErrorGPXM(GPXMError):
    pass