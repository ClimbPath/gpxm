export class GPXMError extends Error {
    constructor(message) {
        super(message);
        this.name = 'GPXMError';
    }
}

export class InvalidFormatError extends GPXMError {
    constructor(message) {
        super(message);
        this.name = 'InvalidFormatError';
    }
}

export class CompressionError extends GPXMError {
    constructor(message) {
        super(message);
        this.name = 'CompressionError';
    }
}