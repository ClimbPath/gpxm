class GpxmException implements Exception {
  final String message;

  const GpxmException(this.message);

  @override
  String toString() => '$runtimeType: $message';
}

final class InvalidFormatException extends GpxmException {
  const InvalidFormatException(super.message);
}

final class CompressionException extends GpxmException {
  const CompressionException(super.message);
}

final class GpxmIoException extends GpxmException {
  const GpxmIoException(super.message);
}