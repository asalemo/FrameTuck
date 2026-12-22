// Isolate the cache and all fixture paths, including when a release executable is supplied.
import {execFileSync} from 'node:child_process'
import {copyFileSync,mkdtempSync,writeFileSync,mkdirSync,rmSync,readdirSync,appendFileSync} from 'node:fs'
import {join,resolve} from 'node:path'
import {tmpdir} from 'node:os'
import assert from 'node:assert/strict'
const dir=mkdtempSync(join(tmpdir(),'FrameTuck scan '))
const name=process.platform==='win32'?'frametuck.exe':'frametuck'
const exe=join(dir,name),videos=join(dir,'videos')
const run=(cmd,args,env=process.env)=>execFileSync(cmd,args,{encoding:'utf8',windowsHide:true,env,timeout:60000})
try{
  copyFileSync(resolve(process.argv[2]||'target/debug/'+name),exe)
  writeFileSync(join(dir,'portable.ini'),'')
  mkdirSync(videos)
  const src=join(videos,'0.mp4')
  run('ffmpeg',['-v','error','-f','lavfi','-i','testsrc2=s=160x90:r=15:d=1','-c:v','libx264','-threads','2',src])
  for(let i=1;i<48;i++)copyFileSync(src,join(videos,i+'.mp4'))
  const scan=(env)=>JSON.parse(run(exe,['scan',videos,'--json'],env))
  const cold=scan(),warm=scan()
  assert.equal(cold.files.length,48)
  assert.equal(cold.cached,0)
  assert.equal(warm.cached,48)
  assert.deepEqual(warm.files.map(f=>f.name).sort(),cold.files.map(f=>f.name).sort())
  assert.equal(new Set(warm.files.map(f=>f.id)).size,48)
  const cache=join(dir,'FrameTuckData','scan-cache-v1')
  const first=readdirSync(cache,{recursive:true}).find(f=>f.endsWith('.meta'))
  writeFileSync(join(cache,first),'invalid')
  assert.equal(scan().cached,47)
  appendFileSync(src,Buffer.alloc(10))
  assert.equal(scan().cached,47)
  assert.equal(scan().cached,48)
  assert.equal(scan({...process.env,FRAMETUCK_NO_CACHE:'1'}).cached,0)
  console.log('48 files, cold',cold.elapsedMs,'ms, warm',warm.elapsedMs,'ms. Corruption, invalidation and bypass OK')
}finally{rmSync(dir,{recursive:true,force:true})}
