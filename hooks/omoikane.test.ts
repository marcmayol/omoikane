import { expect, mock, test } from 'claude-code/testing'

// The install path end to end, with the machine beneath the plugin mocked: Windows, no `omoi` yet,
// curl "downloads" whatever the test serves. Nothing runs and nothing touches the disk.

const PKG = 'omoi-x86_64-pc-windows-msvc.zip'
// Loading the module and the BigInt signature check take a while on a busy machine.
const SLOW = { timeoutMs: 30_000 }

function b64(text: string): string {
  return btoa(text)
}

// Serves the plugin manifest, the downloaded files and the PATH lookups; records every command run.
function machine(on: any, files: Record<string, string>, onPath: string[] = []) {
  const ran: string[][] = []
  const toasts: string[] = []
  mock.env(on, { OS: 'Windows_NT', USERPROFILE: 'C:/u', SystemRoot: 'C:\\Windows', PATH: '.;tools;C:\\proj' })
  const file = (path: string) => Object.entries(files).find(([name]) => path.endsWith(name))?.[1]
  on('fs.read', (_: any, e: any) => {
    if (e.path.endsWith('plugin.json')) return { value: JSON.stringify({ version: '9.9.9' }) }
    const f = file(e.path)
    if (f === undefined) return { deny: `${e.path} failed: ENOENT` }
    const part = f.slice(e.offset ?? 0, (e.offset ?? 0) + (e.length ?? f.length))
    return { value: e.as === 'bytes' ? { base64: b64(part) } : part }
  })
  on('fs.stat', (_: any, e: any) => {
    const f = file(e.path)
    return f === undefined ? { deny: `${e.path} failed: ENOENT` } : { value: { kind: 'file', size: f.length, mtimeMs: 0, isLink: false } }
  })
  // On a Linux host the engine resolves a Windows path against the working folder before the hook
  // sees it ("/repo/C:\proj\omoi.exe"), so it is matched by its end, with either separator.
  const slash = (p: string) => p.replace(/\\/g, '/')
  on('fs.exists', (_: any, e: any) => ({ value: onPath.some((p) => slash(e.path) === slash(p) || slash(e.path).endsWith(`/${slash(p)}`)) }))
  // Before 1.21 SHA256SUMS also came through the host's fetch: served too, so that path is exercised.
  on('http.fetch', (_: any, e: any) => {
    const f = file(e.url)
    return { value: { status: f === undefined ? 404 : 200, ok: f !== undefined, headers: {}, text: f ?? '' } }
  })
  on('ui.toast', (_: any, e: any) => {
    toasts.push(e.text)
    return { value: undefined }
  })
  on('process.run', (_: any, e: any) => {
    ran.push([...e.argv])
    // No omoi answers a version: it has to be installed.
    return { value: { exitCode: e.argv.includes('--version') ? 1 : 0, stdout: '', stderr: '' } }
  })
  return { ran, toasts }
}

test('a Release whose SHA256SUMS signature does not verify installs nothing', SLOW, async ($, on) => {
  const { ran, toasts } = machine(on, {
    SHA256SUMS: `${'a'.repeat(64)}  ${PKG}\n`,
    'SHA256SUMS.sig': 'x'.repeat(64),
    [PKG]: 'not omoi',
  })
  const r = (await $.tool.call({ tool: 'mcp__omoikane__search', query: 'x' } as never)) as { deny?: string }
  expect(r.deny).toContain('not ready')
  // Neither the package was fetched nor anything unpacked.
  expect(ran.some((argv) => argv.some((a) => a.endsWith(`/${PKG}`)))).toBe(false)
  expect(ran.some((argv) => (argv[0] ?? '').endsWith('tar.exe'))).toBe(false)
  expect(toasts.join('\n')).toContain('install.ps1')
})

test('every tool runs by its absolute path, never a bare name from the project folder', SLOW, async ($, on) => {
  const { ran } = machine(on, { SHA256SUMS: '', 'SHA256SUMS.sig': '' })
  await $.tool.call({ tool: 'mcp__omoikane__search', query: 'x' } as never)
  expect(ran.length > 0).toBe(true)
  for (const argv of ran) {
    expect(/^([A-Za-z]:[\\/]|\/)/.test(argv[0] ?? '')).toBe(true)
  }
})

test('an omoi on the PATH is taken by its absolute path; relative PATH entries are skipped', SLOW, async ($, on) => {
  const { ran } = machine(on, { SHA256SUMS: '', 'SHA256SUMS.sig': '' }, ['C:\\proj\\omoi.exe', 'tools\\omoi.exe', '.\\omoi.exe'])
  await $.tool.call({ tool: 'mcp__omoikane__search', query: 'x' } as never)
  const versions = ran.filter((argv) => argv[1] === '--version').map((argv) => argv[0])
  expect(versions).toEqual(['C:/u/.omoikane/bin/omoi.exe', 'C:\\proj\\omoi.exe'])
})
