import { InvalidFormatError } from './exceptions.js';

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder('utf-8', { fatal: true });

export function encodeZigZag(value) {
  const n = BigInt(value);
  return (n << 1n) ^ (n >> 63n);
}

export function decodeZigZag(value) {
  const n = BigInt(value);
  return (n >> 1n) ^ -(n & 1n);
}

export function encodeUnsigned(value, target) {
  let n = BigInt(value);
  if (n < 0n) {
    throw new InvalidFormatError('Unsigned varint value cannot be negative.');
  }

  while (n >= 0x80n) {
    target.push(Number((n & 0x7fn) | 0x80n));
    n >>= 7n;
  }

  target.push(Number(n));
}

export function decodeUnsigned(data, state) {
  let result = 0n;
  let shift = 0n;

  while (true) {
    if (state.offset >= data.byteLength) {
      throw new InvalidFormatError('Unexpected end of varint stream.');
    }

    const byte = BigInt(data[state.offset]);
    state.offset += 1;

    if (shift > 56n) {
      throw new InvalidFormatError('Varint value overflows 64-bit integer.');
    }

    result |= (byte & 0x7fn) << shift;

    if ((byte & 0x80n) === 0n) {
      return result;
    }

    shift += 7n;
  }
}

export function encodeSigned(value, target) {
  encodeUnsigned(encodeZigZag(value), target);
}

export function decodeSigned(data, state) {
  return decodeZigZag(decodeUnsigned(data, state));
}

export function encodeString(value, target) {
  const bytes = textEncoder.encode(value);
  encodeUnsigned(bytes.byteLength, target);
  for (let i = 0; i < bytes.byteLength; i++) {
    target.push(bytes[i]);
  }
}

export function decodeString(data, state) {
  const byteLength = Number(decodeUnsigned(data, state));
  if (byteLength < 0 || state.offset + byteLength > data.byteLength) {
    throw new InvalidFormatError('Unexpected end of string in delta payload.');
  }

  const slice = data.subarray(state.offset, state.offset + byteLength);
  state.offset += byteLength;

  return textDecoder.decode(slice);
}