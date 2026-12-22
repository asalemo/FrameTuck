let queueRevision=null,queueWrite=Promise.resolve()
async function readQueue(){
 try{
  const snapshot=await invoke('queue_snapshot',{revision:0,payload:null})
  if(!Number.isInteger(snapshot?.revision))return
  queueRevision=snapshot.revision
  if(snapshot.data){
   sessions=JSON.parse(snapshot.data)
   updateHistory()
  }else if(sessions.length)saveQueue()
 }catch{storageWarning=t('Historique local indisponible.')}
}
function saveQueue(){
 if(queueRevision===null)return
 const payload=JSON.stringify(sessions)
 queueWrite=queueWrite.then(async()=>{
  if(conflicted)return
  try{
   const next=await invoke('queue_snapshot',{revision:queueRevision,payload})
   queueRevision=next.revision
  }catch(e){
   conflicted=true
   storageWarning=t('Sauvegarde locale impossible. Reprise non garantie.')+' '+String(e)
   status(storageWarning)
  }
 })
}
function insideWindow(){
 if($('resourceMode').value!=='schedule')return true
 const now=new Date(),time=now.toTimeString().slice(0,5),a=$('fromHour').value,b=$('toHour').value
 return a===b||(!a||!b)||(a<b?time>=a&&time<b:time>=a||time<b)
}
function calibrationKey(v,o){
 return ['frametuck.gpu.v2',o.codec,o.limit,o.speed,o.quality,o.transform.threads,o.transform.crop,o.transform.fps,o.transform.min_vmaf||0,o.transform.vmaf_mode||'',o.transform.vmaf_device||'',!!o.transform.hw_decode,v.codec,v.w,v.h,v.bitDepth||8].join(':')
}
const calibrationMemory=new Map()
function saveCalibration(video,opts,best,rows){
 rows=rows.filter(r=>!r.unstable&&!r.baseline?.busy)
 const single=Math.min(...rows.filter(r=>r.mode!=='dual'&&r.ms>0).map(r=>r.ms))
 const pair=rows.filter(r=>r.mode==='dual'&&r.ms>0).sort((a,b)=>a.ms-b.ms)[0]
 const key=calibrationKey(video,opts),entry={jobs:best.jobs,mode:best.mode,ms:best.ms,at:Date.now(),gain:pair&&Number.isFinite(single)?Math.round(100*(1-pair.ms/single)):null}
 calibrationMemory.set(key,entry)
 try{localStorage.setItem(key,JSON.stringify(entry))}catch{}
}
function useCalibration(){
 const video=selected()[0]?.video
 const info=$('calibrationInfo')
 info.hidden=false
 info.textContent=t('Tester les performances')
 if(!video)return false
 const key=calibrationKey(video,options())
 let c=calibrationMemory.get(key)
 try{c??=JSON.parse(localStorage.getItem(key))}catch{}
 if(!c||!['nvenc','amf','dual'].includes(c.mode)||![1,2,3,4].includes(c.jobs)||!(c.ms>0)||!(Date.now()-c.at<30*86400000))return false
 $('engine').value=c.mode
 $('workers').value=c.jobs
 if(c.mode==='dual')$('gpuPolicy').value='fixed'
 info.textContent=c.mode.toUpperCase()+' × '+c.jobs+' · '+(c.ms/1000).toFixed(2)+' s'+(Number.isFinite(c.gain)?' · Dual Δt '+(-c.gain)+' %':'')
 syncSettings()
 return true
}
function highLoad(mode,data,held){
 const limits={eco:[55,60],quiet:[55,60],adaptive:[55,60],normal:[80,85],calibrated:[90,92],speed:[96,98]}[mode]
 if(!limits)return false
 const margin=held?10:0
 return data.cpu!=null&&data.cpu>=limits[0]-margin||data.cards.some(c=>Math.max(c.gpu??0,c.encoder??0,c.decoder??0)>=limits[1]-margin||(c.temp??0)>=(held?78:84))
}
function guardBatch(){
 let owned=false,running=false,closed=false,hot=false
 const mode=$('resourceMode').value
 const poll=async()=>{
  if(running||closed||!busy)return
  running=true
  try{
   const activity=mode==='adaptive'?await invoke('activity'):null
   const hold=hot||!insideWindow()||!!activity?.fullscreen||!!activity?.active
   if(closed||!busy||diskBlocked)return
   if(hold&&!paused){await $('pause').onclick();owned=paused}
   else if(!hold&&owned&&paused){await $('pause').onclick();owned=false}
  }finally{running=false}
 }
 const timer=['adaptive','schedule','eco'].includes(mode)?setInterval(poll,4000):null
 const sensor=$('sensorInfo'),monitor=$('thermal').checked
 let checking=false,held=false
 const measure=async()=>{
  if(checking||closed)return
  checking=true
  try{
   const data=await invoke('gpu_temperature')
   if(closed||!data?.cards)return
   hot=mode==='eco'&&Number.isFinite(data.soc)&&data.soc>=(hot?70:78)
   const high=highLoad(mode,data,held)
   if(held!==high){await invoke('pressure',{high});held=high}
   const value=(n,unit)=>Number.isFinite(n)?Math.round(n)+unit:'—'
   sensor.hidden=!monitor&&!held&&!hot
   sensor.textContent=(held?'↓ ×1 · ':'')+'CPU '+value(data.cpu,'%')+(Number.isFinite(data.soc)?' · SoC '+value(data.soc,' °C'):'')+data.cards.map(c=>' · NVIDIA '+c.id+' '+value(c.gpu,'%')+' · NVENC '+value(c.encoder,'%')+' · NVDEC '+value(c.decoder,'%')+' · '+value(c.temp,' °C')+' · '+value(c.watts,' W')).join('')
  }catch{hot=false;if(held&&!closed){held=false;await invoke('pressure',{high:false}).catch(()=>{})}}
  finally{checking=false}
 }
 const thermo=monitor||!['manual','schedule'].includes(mode)?setInterval(measure,4000):null
 if(thermo)measure()
 return ()=>{closed=true;clearInterval(timer);clearInterval(thermo);sensor.hidden=true;if(held)invoke('pressure',{high:false}).catch(()=>{})}
}
function resources(){
 const mode=$('resourceMode').value
 $('hours').hidden=mode!=='schedule'
 $('calibrationInfo').hidden=mode!=='calibrated'
 if(mode==='calibrated'){if(!useCalibration()){$('resourceMode').value='manual';status(t('Tester les performances'))};return}
 if(mode==='manual'||mode==='schedule')return
 if(mode==='adaptive'&&$('engine').value==='dual'){
  $('workers').value='2';$('threads').value='2'
 }else if(mode==='quiet'||mode==='adaptive'||mode==='eco'){
  if(mode==='eco')$('speed').value='fast'
  if($('engine').value==='dual')$('engine').value='auto'
  $('workers').value='1';$('threads').value='2'
 }else{
  $('workers').value='2';$('threads').value=mode==='speed'?'0':'4'
 }
 syncSettings()
}
async function autoGoal(){
 const key=$('goal').value
 if(!key)return
 const opts=presetOptions(key)
 if(['archive','balanced','compact'].includes(key)){
  opts.threshold=0
  opts.transform.min_vmaf={archive:96,balanced:92,compact:90}[key]
  opts.transform.vmaf_mode=key==='archive'?'archive':'balanced'
 }
 opts.engine='auto'
 opts.transform.hw_decode=true
 opts.transform.workers=2
 opts.transform.threads=4
 $('preset').value=key
 applySettings(opts);resources();clearEstimates();refresh()
}
async function reviewSelection(){
 if(busy)return
 const items=selected()
 if(!items.length)return
 lock(true)
 try{
  const review=await invoke('review_files',{ids:items.map(x=>x.video.id)})
  const lookup=new Map(items.map(row=>[row.video.id,row]))
  const excluded=new Set(review.map(x=>x.id))
  for(const {video} of items){
   if(!excluded.has(video.id)&&video.projection?.key===studio.signature&&video.projection?.gain<video.size*0.05)
    review.push({id:video.id,reason:'Gain estimé < 5 %'})
  }
  for(const item of review){
   const row=lookup.get(item.id)
   if(row){row.box.checked=false;row.state.textContent=t(item.reason)}
  }
  status(review.length+' · '+t('Ignorées · recochez pour forcer'))
 }catch(e){status(String(e))}finally{lock(false)}
}
let finishedCopies=[]
function compareCopy(){
 panel(t('Comparer'))
 const pick=element('select','')
 finishedCopies.forEach(({name,id})=>pick.add(new Option(name,id)))
 const area=element('div','',$('details'),'compare')
 const images=['before','after'].map(()=>element('img','',element('div','',area,'layer')))
 const split=element('input','')
 split.type='range';split.value=50;split.setAttribute('aria-label',t('Comparer'))
 split.oninput=()=>area.style.setProperty('--pos',split.value+'%')
 split.oninput()
 const time=element('input','')
 time.type='range';time.value=40;time.max=95;time.setAttribute('aria-label',t('Vidéo'))
 const label=element('small','')
 let token=0
 pick.onchange=time.onchange=async()=>{
  const id=++token
  try{
   const data=await invoke('compare_copy',{index:+pick.value,fraction:+time.value/100})
   if(id!==token)return
   images[0].src=data.before;images[1].src=data.after
   label.textContent=t('Originale')+' / '+t('Copie')+' · '+data.time.toFixed(1)+' s'
  }catch(e){label.textContent=String(e)}
 }
 pick.onchange()
}
function remotePanel(){
 if(busy)return
 panel(t('Conversion distante · SSH'))
 const field=(title,hint)=>{
  const label=element('label',title)
  const input=element('input','',label)
  input.placeholder=hint;input.autocomplete='off';input.spellcheck=false
  return input
 }
 const host=field('OpenSSH · '+t('Alias SSH'),'pi')
 const path=field(t('Chemin distant'),'/mnt/videos')
 const backend=element('select','')
 for(const [key,name] of [['auto','HEVC · '+t('Automatique')],['v4l2m2m','H.264 · V4L2 M2M'],['cpu','HEVC · CPU']])backend.add(new Option(name,key))
 element('small',t('Copies sur le serveur · originaux conservés'))
 const actions=element('div','',$('details'),'split')
 const output=element('p','')
 let ready=false,pending=false
 const update=()=>{
  check.disabled=pending||!host.value.trim()
  estimate.disabled=convert.disabled=!ready||pending||!path.value.startsWith('/')
 }
 const perform=async action=>{
  if(pending)return
  pending=true;update()
  for(const field of [host,path,backend])field.disabled=true
  output.textContent=t('Préparation…')
  lock(true,false)
  try{
   const r=await invoke('remote_job',{host:host.value.trim(),path:path.value,action,backend:backend.value})
   if(action==='check'){
    ready=!!r.version
    output.textContent='FrameTuck '+r.version+' · FFmpeg '+r.runtime
   }else output.textContent=(action==='estimate'?t('Estimer')+' · '+r.estimated:t('Copies')+' · '+r.converted)+' · '+bytes(r.saved||0)
  }catch(e){output.textContent=String(e)}
  finally{
   pending=false;lock(false)
   for(const field of [host,path,backend])field.disabled=false
   update();status(output.textContent)
  }
 }
 const check=element('button',t('Tester'),actions)
 const estimate=element('button',t('Estimer'),actions)
 const convert=element('button',t('Convertir'),actions,'accent')
 check.onclick=()=>perform('check');estimate.onclick=()=>perform('estimate');convert.onclick=()=>perform('compress')
 host.oninput=()=>{ready=false;update()};path.oninput=update;update()
}
function setupAutomation(){
 $('remote').onclick=remotePanel
 $('metricAuto').onclick=async()=>{
  if(busy||$('threshold').disabled)return
  try{
   const metric=await invoke('metric_choice')
   if(busy||$('threshold').disabled)return
   $('threshold').value=metric==='vmaf'?'192':'96'
   $('threshold').dispatchEvent(new Event('input',{bubbles:true}))
   status(metric==='vmaf'?'VMAF ≥ 92':'SSIM ≥ 0.96')
  }catch(e){status(String(e))}
 }
 $('compareCopy').onclick=compareCopy
 $('shutdown').addEventListener('change',()=>{if($('shutdown').checked)$('sleepAfter').checked=false})
 $('sleepAfter').onchange=()=>{if($('sleepAfter').checked)$('shutdown').checked=false}

 $('calibrate').onclick=()=>compareParallel(true)
 $('goal').onchange=autoGoal
 $('resourceMode').onchange=resources
 $('review').onclick=reviewSelection
 $('preset').addEventListener('change',()=>{$('goal').value=''})
}
function savingsChart(job,parent){
 if(!job.sourceBytes)return
 const bar=element('progress','',parent)
 bar.max=job.sourceBytes;bar.value=Math.max(0,job.saved)
 bar.style.width='100%'
 bar.setAttribute('aria-label',t('Gain'))
 element('small',Math.round(job.saved/job.sourceBytes*100)+' % · '+bytes(job.sourceBytes)+' → '+bytes(job.sourceBytes-job.saved),parent)
 for(const [gpu,m] of Object.entries(job.metrics||{})){
   element('small',gpu.toUpperCase()+' · '+m.count+' × · '+bytes(m.saved)+' · '+duration(Math.ceil(m.seconds))+(m.media&&m.seconds?' · '+(m.media/m.seconds).toFixed(2)+'×':''),parent)
   if(m.stages)element('small',stageSummary(m.stages),parent)
 }

}

function stageSummary(s){
 return [['analysis',t('Analyse')],['decodeFilterEncode',t('Décodage + encodage')],['integrity',t('Vérification')],['vmaf','VMAF'],['queueWait',t('Attente')]]
   .filter(([k])=>s[k]>0).map(([k,label])=>label+' '+s[k].toFixed(2)+' s').join(' · ')
}
