// Ed25519 signature verification (RFC 8032, section 5.1.7), for the plugin to check a Release's
// SHA256SUMS against Omoikane's key on every system. The mod runtime has no Ed25519 of its own
// (crypto.subtle only digests) and OpenSSL 3 isn't everywhere (macOS ships LibreSSL), so it is done
// here with BigInt and SHA-512 from crypto.subtle.digest. Verification only: no secret is involved, so
// constant time doesn't matter. Checked against RFC 8032's test vectors in ed25519.test.ts.

const P = 2n ** 255n - 19n
// The order of the base point.
const L = 2n ** 252n + 27742317777372353535851937790883648493n
const D = mod(-121665n * inverse(121666n))
// The square root of -1, used when decoding a point.
const SQRT_M1 = 19681161376707505956807079304988542015446066515923890162744021073123829784752n

// A point in extended coordinates (X:Y:Z:T), with x = X/Z, y = Y/Z, x*y = T/Z.
type Point = [bigint, bigint, bigint, bigint]

const BASE: Point = (() => {
  const x = 15112221349535400772501151409588531511454012693041857206046113283949847762202n
  const y = 46316835694926478169428394003475163141307993866256225615783033603165251855960n
  return [x, y, 1n, mod(x * y)]
})()
const ZERO: Point = [0n, 1n, 1n, 0n]

function mod(a: bigint, m: bigint = P): bigint {
  const r = a % m
  return r >= 0n ? r : r + m
}

function power(base: bigint, exponent: bigint): bigint {
  let result = 1n
  let b = mod(base)
  let e = exponent
  while (e > 0n) {
    if (e & 1n) result = mod(result * b)
    b = mod(b * b)
    e >>= 1n
  }
  return result
}

function inverse(a: bigint): bigint {
  return power(a, P - 2n)
}

// RFC 8032 5.1.4: the addition formula for a = -1, complete, so it also doubles.
function add(p: Point, q: Point): Point {
  const [x1, y1, z1, t1] = p
  const [x2, y2, z2, t2] = q
  const a = mod((y1 - x1) * (y2 - x2))
  const b = mod((y1 + x1) * (y2 + x2))
  const c = mod(t1 * 2n * D * t2)
  const d = mod(z1 * 2n * z2)
  const e = b - a, f = d - c, g = d + c, h = b + a
  return [mod(e * f), mod(g * h), mod(f * g), mod(e * h)]
}

function negate([x, y, z, t]: Point): Point {
  return [mod(-x), y, z, mod(-t)]
}

function multiply(p: Point, scalar: bigint): Point {
  let result = ZERO
  let q = p
  let s = scalar
  while (s > 0n) {
    if (s & 1n) result = add(result, q)
    q = add(q, q)
    s >>= 1n
  }
  return result
}

function littleEndian(bytes: Uint8Array): bigint {
  let n = 0n
  for (let i = bytes.length - 1; i >= 0; i--) n = (n << 8n) | BigInt(bytes[i] ?? 0)
  return n
}

function encode([x, y, z]: Point): Uint8Array {
  const zi = inverse(z)
  const ax = mod(x * zi), ay = mod(y * zi)
  const out = new Uint8Array(32)
  let n = ay
  for (let i = 0; i < 32; i++) {
    out[i] = Number(n & 255n)
    n >>= 8n
  }
  out[31] = (out[31] ?? 0) | (Number(ax & 1n) << 7)
  return out
}

// RFC 8032 5.1.3; undefined for bytes that aren't a point.
function decode(bytes: Uint8Array): Point | undefined {
  if (bytes.length !== 32) return undefined
  const copy = bytes.slice()
  const sign = (copy[31] ?? 0) >> 7
  copy[31] = (copy[31] ?? 0) & 0x7f
  const y = littleEndian(copy)
  if (y >= P) return undefined
  const u = mod(y * y - 1n)
  const v = mod(D * y * y + 1n)
  let x = mod(u * power(v, 3n) * power(u * power(v, 7n), (P - 5n) / 8n))
  const vx2 = mod(v * x * x)
  if (vx2 === mod(-u)) x = mod(x * SQRT_M1)
  else if (vx2 !== u) return undefined
  if (x === 0n && sign === 1) return undefined
  if (Number(x & 1n) !== sign) x = mod(-x)
  return [x, y, 1n, mod(x * y)]
}

function equal(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false
  let diff = 0
  for (let i = 0; i < a.length; i++) diff |= (a[i] ?? 0) ^ (b[i] ?? 0)
  return diff === 0
}

/**
 * Whether `signature` is `publicKey`'s Ed25519 signature of `message` (RFC 8032, with the check that
 * S is below the group order, so a signature can't be altered into another valid one).
 */
export async function verifyEd25519(publicKey: Uint8Array, message: Uint8Array, signature: Uint8Array): Promise<boolean> {
  if (publicKey.length !== 32 || signature.length !== 64) return false
  const a = decode(publicKey)
  const r = signature.slice(0, 32)
  if (a === undefined || decode(r) === undefined) return false
  const s = littleEndian(signature.slice(32))
  if (s >= L) return false
  const input = new Uint8Array(64 + message.length)
  input.set(r, 0)
  input.set(publicKey, 32)
  input.set(message, 64)
  const k = mod(littleEndian(new Uint8Array(await crypto.subtle.digest('SHA-512', input))), L)
  // [S]B = R + [k]A, checked as the encoding of [S]B - [k]A against R's bytes.
  const check = add(multiply(BASE, s), negate(multiply(a, k)))
  return equal(encode(check), r)
}

/** Bytes from standard base64 (what `$.fs.read(path, { as: "bytes" })` answers). */
export function fromBase64(text: string): Uint8Array {
  const binary = atob(text)
  const out = new Uint8Array(binary.length)
  for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i)
  return out
}

/** Bytes from hexadecimal. */
export function fromHex(text: string): Uint8Array {
  const out = new Uint8Array(text.length / 2)
  for (let i = 0; i < out.length; i++) out[i] = parseInt(text.slice(2 * i, 2 * i + 2), 16)
  return out
}
