// What the plugin trusts in a Release before installing its `omoi`: the package's SHA-256 is taken from
// the very SHA256SUMS file whose Ed25519 signature was checked against Omoikane's key, read once from
// disk. Without a signature that verifies, nothing is installed (as `omoi upgrade` does).
import { fromBase64, fromHex, verifyEd25519 } from './ed25519'

// Omoikane's Releases key, the one `omoi upgrade` checks (RELEASE_KEY in src/update.rs).
export const RELEASE_KEY = fromHex('379f181c115e958b783c0c6d3c9faa981633abdef4d8c37c361d4ab01a6a09b9')

const REPO = 'marcmayol/omoikane'

/** How to install `omoi` by hand on this system, for when the plugin can't verify a Release. */
export function manualInstall(windows: boolean): string {
  return windows
    ? `irm https://raw.githubusercontent.com/${REPO}/master/install.ps1 | iex`
    : `curl -fsSL https://raw.githubusercontent.com/${REPO}/master/install.sh | sh`
}

/** A file's bytes through `$.fs.read`, which answers 4 MiB at most per call. */
export async function readBytes($: any, path: string): Promise<Uint8Array> {
  const size: number = (await $.fs.stat(path)).size
  const out = new Uint8Array(size)
  const chunk = 4 * 1024 * 1024
  for (let offset = 0; offset < size; offset += chunk) {
    const { base64 } = await $.fs.read(path, { as: 'bytes', offset, length: Math.min(chunk, size - offset) })
    const part = fromBase64(base64)
    if (offset + part.length > size) throw new Error(`${path} changed while it was read`)
    out.set(part, offset)
  }
  return out
}

/** The SHA-256 of a file, in lowercase hexadecimal, with crypto.subtle (no external tool). */
export async function sha256File($: any, path: string): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', await readBytes($, path)))
  return Array.from(digest, (b) => b.toString(16).padStart(2, '0')).join('')
}

/**
 * The SHA-256 the signed SHA256SUMS at `sumsPath` gives for `pkg`, once its signature at `sigPath`
 * verifies against `key`. Throws, with the manual install command, when the signature is missing or
 * doesn't verify, or when `pkg` isn't listed: nothing may be installed then.
 */
export async function signedChecksum($: any, sumsPath: string, sigPath: string, pkg: string, windows: boolean, key: Uint8Array = RELEASE_KEY): Promise<string> {
  const refuse = (why: string) =>
    new Error(`${why}; nothing was installed. Install omoi by hand with: ${manualInstall(windows)} (or set OMOIKANE_BIN to an omoi you trust)`)
  let sums: Uint8Array, signature: Uint8Array
  try {
    sums = await readBytes($, sumsPath)
    signature = await readBytes($, sigPath)
  } catch {
    throw refuse("the Release's SHA256SUMS or its signature couldn't be read")
  }
  if (!(await verifyEd25519(key, sums, signature))) throw refuse("the Release's signature doesn't match Omoikane's key")
  // SHA256SUMS is ASCII; any other byte has already failed the signature or is simply not matched.
  let text = ''
  for (const b of sums) text += String.fromCharCode(b)
  const expected = text
    .split('\n')
    .map((l) => l.trim().split(/\s+/))
    .find((p) => p[1] === pkg || p[1] === `*${pkg}`)?.[0]
  if (expected === undefined || !/^[0-9a-fA-F]{64}$/.test(expected)) throw refuse(`${pkg} isn't in the signed SHA256SUMS`)
  return expected.toLowerCase()
}
