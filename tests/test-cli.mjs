// Isolated end-to-end contract. Pass a release binary as the first argument if needed.
import assert from 'node:assert/strict'
import {spawn,spawnSync} from 'node:child_process'
import {copyFileSync,existsSync,mkdirSync,mkdtempSync,realpathSync,symlinkSync,readFileSync,rmSync,statSync,writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {dirname,join,resolve} from 'node:path'
import {createInterface} from 'node:readline'

const exe=resolve(process.argv[2]||('target/debug/frametuck'+(process.platform==='win32'?'.exe':'')))
// On macOS /var is a symlink. Start in the physical test directory.
const dir=mkdtempSync(join(realpathSync.native(tmpdir()),'frametuck cli '))
const src=join(dir,'Été 01.mkv')
const out=join(dir,'copies')
const run=(code,...args)=>{
  const p=spawnSync(exe,[...args,'--json'],{encoding:'utf8',cwd:dir,windowsHide:true,timeout:60000})
  if(p.error)throw p.error
  assert.equal(p.status,code,args.join(' ')+'\n'+p.stderr+p.stdout)
  const report=JSON.parse(p.stdout)
  assert.equal(report.exitCode,code)
  return report
}
try {
  assert.ok(run(0,'check').runtime.ffmpeg)
  assert.equal(run(3,'check','--ffmpeg-dir',dir).status,'error')
  for(const args of [
    ['compress',dir,'--no-backup'],['compress',dir,'--replace-originals','--no-backup','--backup-dir',dir],
    ['estimate',dir,'--replace-originals'],['watch',dir,'--replace-originals'],
    ['compress',dir,'--replace-originals','--output',dir],
    ['compress',dir,'--target-size','20MB','--min-ssim','0.96'],
    ['compress',dir,'--gpu','cpu','--gpu','auto'],['compress',dir,'--jobs','0'],
    ['compress',dir,'--profile','nonexistent'],['compress',dir,'--recursiv']
  ])assert.equal(run(2,...args).status,'error')
  const portable=JSON.parse(readFileSync(new URL('../docs/examples/profiles/archive-96.json',import.meta.url)))
  const broken=structuredClone(portable)
  broken.options.minGian=broken.options.minGain
  delete broken.options.minGain
  writeFileSync(join(dir,'broken.json'),JSON.stringify(broken))
  assert.match(run(2,'estimate',dir,'--profile','broken.json').error,/minGian|minGain/)
  const gen=spawnSync('ffmpeg',['-v','error','-f','lavfi','-i','testsrc2=s=640x360:r=24:d=2','-c:v','libx264','-preset','ultrafast','-crf','5',src],{windowsHide:true})
  assert.equal(gen.status,0,gen.error?.message||gen.stderr.toString())
  const original=readFileSync(src)
  mkdirSync(out)
  const nest=join(dir,'sub')
  mkdirSync(nest)
  copyFileSync(src,join(nest,'nested.mkv'))
  const est=run(0,'estimate','.', '--gpu','cpu','--smart')
  assert.equal(est.files.length,1)
  assert.equal(est.files[0].status,'estimated')
  assert.ok(est.files[0].result.score>0)
  assert.ok(!existsSync(join(dir,'_FrameTuck')))
  const args=['compress','.', '--recursive','--profile','compact','--codec','h264','--min-gain','20','--jobs','2','--gpu','cpu','--output',out]
  const batch=run(0,...args)
  assert.equal(batch.converted,2)
  for(const file of batch.files){
    assert.ok(file.result.output.startsWith(join(out,'_FrameTuck')))
    assert.ok(statSync(file.result.output).size<=0.8*original.length)
  }
  const resumed=run(0,...args)
  assert.equal(resumed.skipped,2)
  assert.equal(resumed.files[0].result.reason,'exists')
  writeFileSync(batch.files[0].result.output,'')
  assert.equal(run(1,...args).failed,1)
  assert.deepEqual(readFileSync(src),original)
  const capped=run(0,'compress',src,'--gpu','cpu','--target-size','1MB')
  assert.equal(capped.converted,1)
  assert.ok(statSync(capped.files[0].result.output).size<=1000000)
  writeFileSync(join(dir,'bad.mov'),'invalid')
  const partial=run(1,'compress','.', '--gpu','cpu','--target-size','1MB')
  assert.equal(partial.failed,1)
  assert.equal(partial.skipped,1)
  const profile=structuredClone(portable)
  Object.assign(profile.options,{quality:27,codec:'h264',engine:'cpu',threshold:0})
  profile.name='Local HD'
  const unsafe=structuredClone(profile)
  Object.assign(unsafe.options.transform,{replace:true,output:out})
  writeFileSync(join(dir,'unsafe.ftprofile'),JSON.stringify(unsafe))
  assert.equal(run(2,'compress',src,'--profile','unsafe.ftprofile').status,'error')
  writeFileSync(join(dir,'profile.json'),JSON.stringify(profile))
  writeFileSync(join(dir,'local.ftprofile'),JSON.stringify(profile))
  assert.equal(run(0,'estimate',src,'--profile','Local HD','--profiles-dir',dir).estimated,1)
  assert.equal(run(0,'estimate',src,'--profile','local.ftprofile').estimated,1)
  const shared=spawnSync(exe,['estimate','--json','--profile','Local HD','--',src],{
    env:{...process.env,FRAMETUCK_PROFILES:dir},encoding:'utf8',cwd:dir,windowsHide:true,timeout:60000
  })
  assert.equal(shared.status,0,shared.stdout+shared.stderr)
  assert.equal(JSON.parse(shared.stdout).estimated,1)
  const fromProfile=run(0,'compress',src,'--profile','profile.json')
  assert.equal(fromProfile.converted,1)
  assert.equal(fromProfile.files[0].result.replacement,null)
  assert.ok(fromProfile.files[0].result.output.startsWith(join(dir,'_FrameTuck')))
  assert.deepEqual(readFileSync(src),original)
  const temp=join(dir,'replace-test')
  mkdirSync(temp)
  const file=join(temp,'local.mkv')
  const argsReplace=['compress',file,'--gpu','cpu','--codec','h264','--replace-originals']
  copyFileSync(src,file)
  const permanent=run(0,...argsReplace,'--no-backup').files[0].result
  assert(permanent.permanent&&permanent.replacement===null)
  assert(statSync(file).size<original.length)
  assert(!existsSync(join(temp,'_FrameTuck')))
  copyFileSync(src,file)
  const noGain=run(0,...argsReplace,'--no-backup','--min-gain','90','--quality','16')
  if(!noGain.converted)assert.deepEqual(readFileSync(file),original)
  copyFileSync(src,file)
  const mp4=join(temp,'local.mp4')
  const diff=run(0,...argsReplace,'--format','mp4','--no-backup')
  assert.equal(diff.converted,1)
  assert(!existsSync(file)&&existsSync(mp4)&&!existsSync(join(temp,'_FrameTuck')))
  copyFileSync(src,file)
  const conflict=spawnSync(exe,[...argsReplace,'--format','mp4','--no-backup','--json'],{windowsHide:true})
  assert.notEqual(conflict.status,0)
  assert.deepEqual(readFileSync(file),original)
  const external=join(dir,'external')
  mkdirSync(external)
  const custom=run(0,...argsReplace,'--backup-dir',external).files[0].result.replacement.backup
  assert(custom.startsWith(external))
  assert.deepEqual(readFileSync(custom),original)
  assert.equal(run(0,'restore',dirname(custom)).restored,file)
  assert.deepEqual(readFileSync(file),original)
  const replaced=run(0,'compress',src,'--gpu','cpu','--codec','h264','--replace-originals')
  assert.equal(replaced.converted,1)
  const backup=replaced.files[0].result.replacement.backup
  assert.deepEqual(readFileSync(backup),original)
  assert.ok(statSync(src).size<original.length)
  const restored=run(0,'restore',dirname(backup))
  assert.equal(restored.restored,src)
  assert.ok(existsSync(restored.retained))
  assert.deepEqual(readFileSync(src),original)
  if(process.platform!=='win32'){
    const alias=join(dir,'redirect')
    symlinkSync(out,alias,'dir')
    const rejected=run(1,'compress',src,'--gpu','cpu','--output',join(alias,'missing'))
    assert.equal(rejected.error,'Destination redirigée')
    assert.ok(!existsSync(join(out,'missing')))
  }
  if(spawnSync('ffmpeg',['-hide_banner','-filters'],{encoding:'utf8',windowsHide:true}).stdout?.match(/\blibvmaf\b/)){
    const vm=['--gpu','cpu','--codec','h264','--min-gain','-1','--threads','2','--min-vmaf','80','--vmaf-device','cpu','--no-learning']
    for(const mode of ['fast','balanced','archive','full']){
      const folder=join(dir,mode)
      if(mode!=='full')mkdirSync(folder)
      const report=run(0,'compress',src,...vm,'--vmaf-mode',mode,'--output',folder)
      assert.equal(report.converted,1)
      const result=report.files[0].result
      if(mode==='fast'){
        assert.equal(result.vmaf,null)
        assert.ok(result.analysisRuntime.loopbackSamples>0||result.analysisRuntime.fallbacks>0)
        assert.deepEqual(result.checks,[])
        assert.equal(result.analysis.trials.length,2)
      }else{
        assert.ok(result.vmaf>=80)
        assert.ok(result.checks.every(c=>c.device==='CPU'))
        if(mode==='balanced')assert.ok(result.checks.slice(0,-1).every(c=>c.vmaf<80))
      }
    }
    const copy=join(dir,'verify-before-replace.mkv')
    copyFileSync(src,copy)
    const result=run(0,'compress',copy,...vm,'--vmaf-mode','fast','--replace-originals').files[0].result
    assert.ok(result.vmaf>=80)
    assert.deepEqual(readFileSync(result.replacement.backup),original)
    console.log('VMAF modes and mandatory replacement verification passed')
  }
  console.log('CLI checks passed including SSIM, recursive jobs, resume, cap, profile and backup')
  if(process.env.TEST_WATCH){
    const child=spawn(exe,['watch',nest,'--json','--once','--gpu','cpu','--codec','h264'],{windowsHide:true,timeout:75000,stdio:['ignore','pipe','inherit']})
    const done=new Promise((ok,fail)=>{child.once('error',fail);child.once('close',ok)})
    const events=[]
    for await(const line of createInterface({input:child.stdout})){
      const event=JSON.parse(line)
      events.push(event)
      if(event.status==='ready')copyFileSync(src,join(nest,'new.mkv'))
    }
    assert.equal(await done,0)
    assert.equal(events.length,2)
    assert.equal(events[1].converted,1)
    assert.equal(events[1].files.length,1)
    assert.equal(events[1].files[0].name,'new.mkv')
    console.log('Watch processed one stable arrival and ignored the existing file')
  }
} finally {
  rmSync(dir,{recursive:true,force:true})
}
