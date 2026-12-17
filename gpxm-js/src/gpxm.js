import { Decoder } from './decoder.js';
import { Encoder } from './encoder.js';

const textDecoder = new TextDecoder('utf-8', { fatal: true });

export class GPXM {
    constructor(options = {}) {
        this.encoder = options.encoder ?? new Encoder();
        this.decoder = options.decoder ?? new Decoder(options);
    }

    async encode(gpxData, cleanOptions = null) {
        return this.encoder.encode(gpxData, cleanOptions);
    }

    async decode(gpxmData) {
        return this.decoder.decode(gpxmData);
    }

    async decodeText(gpxmData) {
        const bytes = await this.decoder.decode(gpxmData);
        return textDecoder.decode(bytes);
    }

    inspect(gpxmData) {
        return this.decoder.inspect(gpxmData);
    }
}