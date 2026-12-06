import { expect, test } from 'claude-code/testing'

import { fromHex } from './ed25519'
import { RELEASE_KEY, sha256File, signedChecksum } from './release'

// A key made for these tests, the SHA256SUMS it signed and that signature (made with Node's crypto).
const TEST_KEY = fromHex('56c753597c3b72ea77f572fec042ffd4548ad149875766e3ec4b3cf2bfff393c')
const SUMS =
  'aaaa000000000000000000000000000000000000000000000000000000000001  omoi-x86_64-pc-windows-msvc.zip\n' +
  'bbbb000000000000000000000000000000000000000000000000000000000002  omoi-x86_64-unknown-linux-gnu.tar.gz\n'
const SIGNATURE = fromHex('7687e3374ac55d9998faf25839e59c3ec56c8ea96a89a8979c92451edc2cd11454827eff3d0389d4cb116282d7acdb82bf18364b3e72814e705447006296630d')

function bytesOf(text: string): Uint8Array {
  return Uint8Array.from(text, (c) => c.charCodeAt(0))
}

// A `$` whose file system holds `files`, read the way `$.fs.read` answers (base64, by ranges).
function withFiles(files: Record<string, Uint8Array>): any {
  const get = (path: string) => {
    const f = files[path]
    if (f === undefined) throw new Error(`${path} failed: ENOENT`)
    return f
  }
  return {
    fs: {
      stat: async (path: string) => ({ kind: 'file', size: get(path).length, mtimeMs: 0, isLink: false }),
      read: async (path: string, o: { offset?: number; length?: number }) => {
        const f = get(path)
        const start = o.offset ?? 0
        const part = f.slice(start, start + (o.length ?? f.length))
        let binary = ''
        for (const b of part) binary += String.fromCharCode(b)
        return { base64: btoa(binary) }
      },
    },
  }
}

test('the checksum comes from the SHA256SUMS whose signature verified', async () => {
  const $ = withFiles({ sums: bytesOf(SUMS), sig: SIGNATURE })
  expect(await signedChecksum($, 'sums', 'sig', 'omoi-x86_64-unknown-linux-gnu.tar.gz', false, TEST_KEY)).toBe(
    'bbbb000000000000000000000000000000000000000000000000000000000002',
  )
})

test('a SHA256SUMS changed after signing installs nothing', async () => {
  // The attacker's package hash in the file, the genuine signature beside it.
  const tampered = SUMS.replace('bbbb', 'eeee')
  const $ = withFiles({ sums: bytesOf(tampered), sig: SIGNATURE })
  await expect(signedChecksum($, 'sums', 'sig', 'omoi-x86_64-unknown-linux-gnu.tar.gz', false, TEST_KEY)).rejects.toThrow(/signature/)
})

test('without a signature, or with another key, nothing is installed and the manual command is given', async () => {
  const unsigned = withFiles({ sums: bytesOf(SUMS) })
  await expect(signedChecksum(unsigned, 'sums', 'sig', 'omoi-x86_64-pc-windows-msvc.zip', true, TEST_KEY)).rejects.toThrow(/install\.ps1/)
  // Signed with the test key: Omoikane's own key refuses it.
  const $ = withFiles({ sums: bytesOf(SUMS), sig: SIGNATURE })
  await expect(signedChecksum($, 'sums', 'sig', 'omoi-x86_64-unknown-linux-gnu.tar.gz', false, RELEASE_KEY)).rejects.toThrow(/install\.sh/)
})

test('a package not in the signed SHA256SUMS is refused', async () => {
  const $ = withFiles({ sums: bytesOf(SUMS), sig: SIGNATURE })
  await expect(signedChecksum($, 'sums', 'sig', 'omoi-aarch64-apple-darwin.tar.gz', false, TEST_KEY)).rejects.toThrow(/isn't in the signed/)
})

test('the SHA-256 of a file read in ranges', async () => {
  const $ = withFiles({ f: bytesOf('abc') })
  expect(await sha256File($, 'f')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad')
})
