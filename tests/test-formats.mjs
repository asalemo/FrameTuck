// End-to-end test, all fixtures and the portable profile are disposable.
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {copyFileSync,mkdirSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {basename,dirname,join,resolve} from 'node:path'

const binary=resolve(process.argv[2]||('target/debug/frametuck'+(process.platform==='win32'?'.exe':'')))
const dir=mkdtempSync(join(tmpdir(),'FrameTuck formats '))
const env={...process.env}
delete env.FRAMETUCK_PROFILES
function run(exe,args,status=0){
  const child=spawnSync(exe,args,{cwd:dir,env,encoding:'utf8',windowsHide:true,timeout:90000})
  if(child.error)throw child.error
  assert.equal(child.status,status,[exe,...args,child.stderr,child.stdout].join(' '))
  return child.stdout
}
const ff=(...args)=>run('ffmpeg',['-v','error','-nostdin',...args])
const probe=(file,...args)=>JSON.parse(run('ffprobe',['-v','error','-of','json',...args,file]))
const cli=(status,...args)=>JSON.parse(run(exe,[...args,'--json'],status))
function convert(file,...args){
  const report=cli(0,'compress',file,...args)
  assert.equal(report.converted,1,JSON.stringify(report))
  const result=report.files[0].result
  ff('-xerror','-i',result.output,'-f','null','-')
  return result
}
const hash=(file,map)=>ff('-i',file,'-map',map,'-c','copy','-f','hash','-')
const pattern='testsrc2=s=320x180:r=15:d=2'
const exe=join(dir,'bin',basename(binary))
try{
  mkdirSync(join(dir,'bin'))
  copyFileSync(binary,exe)
  assert.equal(cli(0,'check').portable,false)
  writeFileSync(join(dir,'portable.ini'),'')
  assert.equal(cli(0,'check').portable,true)
  mkdirSync(join(dir,'FrameTuckData'))
  writeFileSync(join(dir,'FrameTuckData','profile-folder.json'),JSON.stringify(dir))
  const profile=JSON.parse(readFileSync(new URL('../docs/examples/profiles/archive-96.json',import.meta.url)))
  profile.name='Portrait'
  Object.assign(profile.options,{format:'mov',codec:'h264',engine:'cpu',threshold:0,minGain:-1})
  profile.options.transform.extra='-g 12 -bf 2 -refs 2'
  writeFileSync(join(dir,'portable.ftprofile'),JSON.stringify(profile))
  ff('-f','lavfi','-i',pattern,'-f','lavfi','-i','sine=duration=2','-c:a','aac','-c:v','libx264','-preset','ultrafast','-crf','5','input.mp4')
  const original=readFileSync(join(dir,'input.mp4'))
  if(cli(0,'check').vmaf){
    const adaptive=['--gpu','cpu','--threads','2','--codec','h264','--min-vmaf','80','--min-gain','-1']
    const result=convert('input.mp4',...adaptive)
    assert.equal(result.analysis.metric,'VMAF')
    assert(result.analysis.trials.length>1)
    assert(result.vmaf>=80)
    assert(result.checks.some(c=>c.quality===result.quality&&c.vmaf===result.vmaf))
    assert.deepEqual(readFileSync(join(dir,'input.mp4')),original)
    const reject=cli(0,'compress','input.mp4','--gpu','cpu','--threads','2','--min-vmaf','92','--min-gain','90')
    assert.equal(reject.converted,0)
    assert.deepEqual(readFileSync(join(dir,'input.mp4')),original)
  }
  for(const [preset,codec] of [['vp9','vp9'],['webm','av1']]){
    const result=convert('input.mp4','--profile',preset,'--gpu','cpu','--min-gain','-1')
    assert.match(result.output,/\.webm$/)
    assert.deepEqual(probe(result.output,'-show_streams').streams.map(s=>s.codec_name),[codec,'opus'])
  }
  writeFileSync(join(dir,'words.srt'),'1\n00:00:00,000 --> 00:00:01,000\nFilm local\n')
  ff('-i','input.mp4','-i','words.srt','-map','0','-map','1','-c','copy','sub.mkv')
  const subtitles=convert('sub.mkv','--profile','vp9','--audio','opus192','--min-gain','-1')
  assert.deepEqual(probe(subtitles.output,'-show_streams').streams.map(s=>s.codec_name),['vp9','opus','webvtt'])
  assert.equal(cli(1,'compress','sub.mkv','--remux','--format','webm').failed,1)
  for(const preset of ['mov','vp9']){
    const source='backup-'+preset+'.mp4'
    copyFileSync(join(dir,'input.mp4'),join(dir,source))
    const result=convert(source,'--profile',preset,'--gpu','cpu','--replace-originals','--hw-decode','--threads','2')
    assert.equal(result.hwDecodeRequested,false)
    assert.equal(result.decoder,'CPU')
    assert.deepEqual(readFileSync(result.replacement.backup),original)
    const receipt=cli(0,'restore',dirname(result.replacement.backup))
    assert.deepEqual(readFileSync(receipt.restored),original)
  }
  const estimate=cli(0,'estimate','input.mp4','--profile','remux').files[0].result
  assert.equal(estimate.remux,true)
  assert.equal(estimate.score,undefined)
  assert.doesNotMatch(run(exe,['estimate','input.mp4','--remux']),/SSIM/)
  const copy=convert('input.mp4','--remux','--format','mov')
  assert.equal(copy.mode,'copy')
  for(const map of ['0:v:0','0:a:0'])assert.equal(hash(copy.output,map),hash('input.mp4',map))
  const matrix=spawnSync('ffmpeg',['-hide_banner','-h','full'],{encoding:'utf8',windowsHide:true,maxBuffer:8*1024*1024}).stdout.includes('-display_rotation')
  ff(...matrix?['-display_rotation:v:0','90','-i','input.mp4']:['-i','input.mp4','-metadata:s:v:0','rotate=90'],'-c','copy','portrait.mp4')
  const portrait=convert('portrait.mp4','--profile','Portrait')
  assert.deepEqual([portrait.w,portrait.h,portrait.rotation],[180,320,0])
  assert.match(portrait.output,/ff-g12-bf2-refs2/)
  const turn=convert('portrait.mp4','--remux','--format','mov')
  assert.deepEqual([turn.w,turn.h,turn.rotation],[180,320,90])
  assert.equal(hash(turn.output,'0:v:0'),hash('portrait.mp4','0:v:0'))
  for(const bad of ['-i other.mp4','-bf 9','-refs 0','-g 2 -g 6','-g 5 -y','-g 1.5','-g 0','-g 1001']){
    assert.equal(cli(2,'compress','input.mp4','--ffmpeg-options',bad).status,'error')
  }
  for(const args of [['--remux','--quality','20'],['--format','webm','--codec','h264'],['--format','webm','--audio','aac192'],['--profile','vp9','--ffmpeg-options','-bf 1']]){
    assert.equal(cli(2,'compress','input.mp4',...args).status,'error')
  }
  assert.deepEqual(readFileSync(join(dir,'input.mp4')),original)
  for(const [name,trc] of [['HDR10','smpte2084'],['HLG','arib-std-b67'],['SDR','bt709']]){
    const prim=name==='SDR'?'bt709':'bt2020'
    const matrix=name==='SDR'?'bt709':'bt2020nc'
    const tags=name==='HDR10'?':master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1):max-cll=1000,400':''
    const file=name+'.mkv'
    ff('-f','lavfi','-i',pattern+',format=yuv420p10le','-c:v','libx265','-preset','ultrafast','-crf','12','-color_primaries',prim,'-colorspace',matrix,'-color_trc',trc,'-color_range','tv','-x265-params','log-level=error:pools=2:colorprim='+prim+':transfer='+trc+':colormatrix='+matrix+tags,file)
    const result=convert(file,'--profile','balanced','--min-gain','-1')
    assert.deepEqual([result.mode,result.bitDepth,result.transfer],['cpu',10,trc])
    const frames=path=>probe(path,'-show_frames','-read_intervals','%+#6').frames[0]
    const after=frames(result.output)
    assert.deepEqual([after.pix_fmt,after.color_primaries,after.color_space,after.color_transfer],['yuv420p10le',prim,matrix,trc])
    if(tags){
      const staticData=frame=>frame.side_data_list.filter(d=>/Mastering display|Content light/.test(d.side_data_type))
      assert.equal(staticData(after).length,2)
      assert.deepEqual(staticData(after),staticData(frames(file)))
      assert.equal(cli(1,'compress',file,'--profile','mov').failed,1)
    }
  }
  console.log('Formats OK · portable, AV1/VP9 + Opus, MOV, remux hashes, portrait, expert, 10-bit SDR/PQ/HLG')
}finally{rmSync(dir,{recursive:true,force:true})}

