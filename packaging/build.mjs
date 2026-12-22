// Build only local installers. No publishing or repository credentials are used.
import {existsSync} from 'node:fs'
import {spawnSync} from 'node:child_process'
import {fileURLToPath} from 'node:url'
import {homedir} from 'node:os'
import {resolve} from 'node:path'

const cwd=resolve(fileURLToPath(new URL('../',import.meta.url)))
// Both release binaries can embed source paths in panic locations.
const paths=[[homedir(),'/builder'],[cwd,'/source']]
const flags=paths.flatMap(([p,alias])=>[...new Set([p,p.replaceAll('\\','/')])].map(path=>'--remap-path-prefix='+path+'='+alias))
const custom=process.env.CARGO_ENCODED_RUSTFLAGS??process.env.RUSTFLAGS?.trim().split(/\s+/).join('\x1f')
process.env.CARGO_ENCODED_RUSTFLAGS=[custom,...flags].filter(Boolean).join('\x1f')

const cli=process.argv.includes('--cli')
const bundles={win32:'nsis',linux:'deb',darwin:'app,dmg'}[process.platform]
if(!bundles)throw Error('Unsupported desktop target')
if(!cli)await import('./notices.mjs')
const cuda=process.platform==='win32'&&existsSync(resolve(cwd,'bin/frametuck-vmaf-cuda.exe'))
const resources=cuda?['--config',JSON.stringify({bundle:{resources:['LICENSE','THIRD-PARTY-NOTICES.txt','bin/frametuck-vmaf-cuda.exe','bin/VMAF-NOTICES.txt']}})]:[]
const build=cli?spawnSync('cargo',['build','--locked','--release','-p','frametuck'],{cwd,stdio:'inherit'}):spawnSync(process.execPath,['node_modules/@tauri-apps/cli/tauri.js','build','--ci','--no-sign','--bundles',bundles,...resources,'--','--locked'],{
  cwd,stdio:'inherit'
})
if(build.error)throw build.error
process.exitCode=build.status??1
