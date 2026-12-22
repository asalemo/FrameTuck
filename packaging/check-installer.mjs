// Compare an extracted NSIS payload to the portable binary without changing either file.
import {readFileSync} from 'node:fs'
import {execFileSync} from 'node:child_process'
import {fileURLToPath} from 'node:url'
import assert from 'node:assert/strict'
const portable=fileURLToPath(new URL('../target/release/squeeze-video.exe',import.meta.url))
const unpacked=process.argv[2]
assert(unpacked,'Pass the path to the executable extracted from the NSIS installer')
const expected=readFileSync(portable)
const marker='__TAURI_BUNDLE_TYPE_VAR_UNK'
const i=expected.indexOf(marker)
assert(i>=0 && expected.lastIndexOf(marker)===i,'Missing or ambiguous Tauri marker')
expected.write('__TAURI_BUNDLE_TYPE_VAR_NSS',i,'ascii')
assert(expected.equals(readFileSync(unpacked)),'Unexpected difference in installer contents')
for (const path of [portable,unpacked])execFileSync(path,['--check'],{windowsHide:true})
console.log('NSIS payload verified. Both dependency checks passed.')
