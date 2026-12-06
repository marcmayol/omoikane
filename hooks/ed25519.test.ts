import { expect, test } from 'claude-code/testing'

import { fromHex, verifyEd25519 } from './ed25519'

// RFC 8032, section 7.1: TEST 1, 2, 3 and TEST SHA(abc). [public key, message, signature]
const VECTORS: [string, string, string][] = [
  [
    'd75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a',
    '',
    'e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b',
  ],
  [
    '3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c',
    '72',
    '92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00',
  ],
  [
    'fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025',
    'af82',
    '6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a',
  ],
  [
    'ec172b93ad5e563bf4932c70e1245034c35467ef2efd4d64ebf819683467e2bf',
    'ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f',
    'dc2a4459e7369633a52b1bf277839a00201009a3efbf3ecb69bea2186c26b58909351fc9ac90b3ecfdfbc7c66431e0303dca179c138ac17ad9bef1177331a704',
  ],
]

test('accepts the RFC 8032 test vectors', { timeoutMs: 30_000 }, async () => {
  for (const [key, message, signature] of VECTORS) {
    expect(await verifyEd25519(fromHex(key), fromHex(message), fromHex(signature))).toBe(true)
  }
})

test('refuses a changed message, signature or key', { timeoutMs: 30_000 }, async () => {
  for (const [key, message, signature] of VECTORS) {
    const m = fromHex(message + '00')
    expect(await verifyEd25519(fromHex(key), m, fromHex(signature))).toBe(false)
    for (const at of [0, 31, 32, 63]) {
      const s = fromHex(signature)
      s[at] = (s[at] ?? 0) ^ 1
      expect(await verifyEd25519(fromHex(key), fromHex(message), s)).toBe(false)
    }
    const k = fromHex(key)
    k[0] = (k[0] ?? 0) ^ 1
    expect(await verifyEd25519(k, fromHex(message), fromHex(signature))).toBe(false)
  }
})

test('refuses S at or above the group order and bad lengths', async () => {
  const [key, message, signature] = VECTORS[1] as [string, string, string]
  // S + L: the same point equation holds, but the signature isn't canonical.
  const L = 2n ** 252n + 27742317777372353535851937790883648493n
  const sig = fromHex(signature)
  let s = 0n
  for (let i = 63; i >= 32; i--) s = (s << 8n) | BigInt(sig[i] ?? 0)
  s += L
  for (let i = 32; i < 64; i++) {
    sig[i] = Number(s & 255n)
    s >>= 8n
  }
  expect(await verifyEd25519(fromHex(key), fromHex(message), sig)).toBe(false)
  expect(await verifyEd25519(fromHex(key), fromHex(message), fromHex(signature).slice(0, 63))).toBe(false)
  expect(await verifyEd25519(fromHex(key).slice(1), fromHex(message), fromHex(signature))).toBe(false)
})
