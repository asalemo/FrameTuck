const $ = id => document.getElementById(id)
const {invoke, Channel} = window.__TAURI__.core
const rows = new Map()
const progress = document.querySelector('footer progress')
let explicitPaths=null,output=null,filesMode=false
let busy = false, scanComplete = false, scanned = '', count = 0
const bytes = n => studioSize(n)
const selected = () => visibleRows().filter(r => r.box.checked)
function status(text){ $('status').textContent = storageWarning ? text+' · '+storageWarning : text;studioNotice($('status').textContent) }
let spaceTimer,spaceRevision=0
function scheduleSpace(){
  clearTimeout(spaceTimer)
  const revision=++spaceRevision
  const hint=$('diskHint'),detail=$('diskEstimate')
  hint.hidden=detail.hidden=true
  if(busy||!scanComplete)return
  spaceTimer=setTimeout(async()=>{
    const ids=selected().map(r=>r.video.id)
    if(!ids.length)return
    const replaceOriginals=replacingFiles()&&!output&&!watchMode,permanent=replaceOriginals&&permanentMode()
    try{
      const data=await invoke('storage',{ids,options:options(),output,replaceOriginals,permanent,backupDir:replaceOriginals&&!permanent?backupBase:null})
      if(revision!==spaceRevision||!data?.length)return
      const summary=data.map(x=>t('Espace nécessaire estimé')+' '+bytes(x.budget)+' · '+t('Espace libre')+' '+(x.free==null?'?':bytes(x.free))).join(' / ')
      hint.textContent='≈ '+bytes(data.reduce((n,x)=>n+x.budget,0))+' · '+t('Espace libre')+' '+data.map(x=>x.free==null?'?':bytes(x.free)).join(' / ')
      detail.textContent=hint.title=summary
      for(const node of [hint,detail]){
        node.classList.toggle('warning',data.some(x=>x.free==null||x.free<x.budget))
        node.hidden=false
      }
    }catch{}
  },300)
}
function refresh(){
  const items = selected()
  queueState()
  syncReplacement()
  const visible=visibleRows().length
  $('summary').textContent = items.length ? t(items.length===1?'1 vidéo sélectionnée':'{n} vidéos sélectionnées').replace('{n}',items.length)+' · '+studioSize(items.reduce((sum,r)=>sum+r.video.size,0)) : t('Aucune sélection')
  $('all').checked = !!items.length && items.length === visible
  $('all').indeterminate = !!items.length && items.length !== visible
  $('start').disabled = busy || !items.length || scanned !== $('path').value
  $('compareParallel').disabled=$('compareDecoders').disabled=$('start').disabled||!!watchMode
  $('estimate').disabled=$('start').disabled
  $('goCommand').disabled=$('start').disabled||!!watchMode
  $('advisor').disabled=$('start').disabled||!!watchMode
  $('watch').disabled=busy||!!explicitPaths||!scanComplete||!scanned||scanned!==$('path').value
  $('lang').disabled=busy
  $('history').disabled=$('health').disabled=$('appMenu').disabled=busy
  $('recursive').disabled=busy||!!watchMode||filesMode
  $('open').disabled = busy || !scanned
  $('smart').disabled = $('all').disabled = busy || !visible
  syncStudio(items)
}
function lock(value, cancelable=true){
  busy = value
  if(!busy)loadVisible()
  document.querySelectorAll('main input, main button, select').forEach(el => {el.disabled = value || el.hasAttribute('data-invalid')})
  syncSettings()
  if(watchMode)lockWatch()
  $('pause').hidden=true
  $('estimate').hidden=value&&cancelable
  $('start').hidden = value && cancelable
  $('stop').hidden = !value || !cancelable
  $('stop').disabled = false
  progress.hidden = !value || !cancelable
  refresh()
}
function videoCodecLabel(video){
  return [video.codec.toUpperCase(),video.bitDepth===10?'10 bit':'',video.hdr?(video.transfer==='arib-std-b67'?'HDR HLG':'HDR PQ'):'',video.rotation?video.rotation+'°':''].filter(Boolean).join(' · ')
}
function updateMetadata(row,video){
    row.querySelector('.sub').textContent=[videoCodecLabel(video),video.w+' × '+video.h,bytes(video.size),duration(video.seconds),video.fps?Math.round(video.fps*100)/100+' fps':null,(bitrate(video)/1e6).toFixed(1)+' Mb/s'].filter(Boolean).join(' · ')

    const metadata=row.querySelector('.meta')
    metadata.querySelector('.trackInfo')?.remove()
    const tracks=video.tracks||[]
    const audio=tracks.filter(t=>t.kind==='audio')
    const subtitles=tracks.filter(t=>t.kind==='subtitle')
    const languages=[...new Set(tracks.map(t=>t.language).filter(lang=>lang!=='und'))]
    element('div',[audio.length+' '+t('Audio'),subtitles.length+' '+t('sous-titres'),...languages].join(' · '),metadata,'trackInfo')
    row.querySelector('.name').onclick=()=>trackPanel(video)
}
function add(video){
  const row = document.createElement('div')
  row.className='row'
  row.innerHTML='<input type="checkbox" disabled><div class="meta"><button class="name"></button><div class="sub"></div></div><div class="state"></div>'
  const box=row.querySelector('input'), state=row.querySelector('.state')
  row.querySelector('.name').textContent=video.name
  row.querySelector('.name').disabled=busy
  row.title=video.name
  box.setAttribute('aria-label',video.name)
  catalog.push({row,video,box,state})
  if(video.error){
    row.querySelector('.name').dataset.invalid='true'
    box.dataset.invalid='true'
    state.classList.add('error')
    state.textContent=t('Exclu')
    row.querySelector('.sub').textContent=t(video.error)
  }else{
    const img=document.createElement('img')
    img.className='thumb';img.alt='';img.dataset.id=video.id
    const view=element('button','',row,'viewClip plain')
    view.append(img)
    view.title=t('Ouvrir dans Conversion')+' · '+video.name
    view.setAttribute('aria-label',view.title)
    view.onclick=()=>openClip(video)
    box.after(view)
    updateMetadata(row,video)
    box.checked=video.explicit||video.recommended
    box.onchange=()=>filterLibrary()
    state.textContent=video.recommended?t('Conseillé'):t('Sur demande')
    const preview=document.createElement('button')
    preview.className='preview'
    preview.textContent=t('Comparer')
    preview.disabled=busy
    preview.onclick=()=>inspectFrame(video,[],null,studio.current?.video===video?studio.point:null)
    row.append(preview)
    rows.set(video.id,{video,box,state,row})
  }
  $('rows').append(row)
  $('empty').hidden=true
  $('total').textContent= quantity(++count,' fichier(s)')
}
async function scan(paths=explicitPaths||[$('path').value],filesOnly=!!explicitPaths&&filesMode,appending=false){
  const folder=paths[0]
  if(busy)return
  if(!folder)return pick()
  if(!engineInfo){
    await engineReady
    if(!engineInfo){
      pendingSource=()=>scan(paths,filesOnly,appending)
      if(!$('panel').open)toolsPanel()
      return
    }
    if(busy)return
  }
  if(watchMode)await stopWatch()
  resetReplacement()
  if(!appending)removedItems.clear()
  $('append').setAttribute('aria-pressed','false')
  scanComplete=false
  filesMode=false
  explicitPaths=null
  $('path').value=folder
  clearBatchResult()
  resetScreen()
  resetLibrary()
  resumeKey=null
  scanned=''; rows.clear(); count=0; $('rows').replaceChildren()
  $('empty').hidden=false; $('emptyTitle').textContent=t('Analyse en cours…'); $('emptyText').textContent=folder
  $('total').textContent='0'+t(' fichiers')
  lock(true); progress.removeAttribute('value'); status(t('Recherche des vidéos…'))
  const onEvent=new Channel()
  const scanStart=performance.now(),recent=[]
  let hits=0,paint=0
  const scanStats=()=>quantity(count,' fichier(s)')+' · '+t('En cache')+' '+hits+' · '+((performance.now()-scanStart)/1000).toFixed(1)+' s'
  $('scanFeed').hidden=false
  $('scanStats').textContent=scanStats()
  $('scanNames').replaceChildren()
  onEvent.onmessage=event=>{
    if(event.discover!=null){
      recent.unshift(event.discover)
      if(recent.length>6)recent.pop()
    }else{
      if(event.cached)hits++
      add(event)
    }
    if(!paint)paint=requestAnimationFrame(()=>{
      paint=0
      $('scanNames').replaceChildren(...recent.map(name=>{
        const item=document.createElement('li')
        item.textContent=name
        item.dir='auto'
        return item
      }))
      $('scanStats').textContent=scanStats()
      status(t('Analyse en cours…')+' · '+scanStats())
    })
  }
  try{
    const {stopped,files}=await invoke('analyze',{paths,filesOnly,recursive:$('recursive').checked,onEvent})
    filesMode=files
    explicitPaths=files||paths.length>1?paths:null
    if(files)for(const item of rows.values())item.box.checked=true
    if(paths.length>1)$('path').value=paths.join('  |  ')
    scanned=$('path').value
    scanComplete=!stopped
    showLibrary()
    status((stopped?t('Analyse interrompue'):t('Analyse terminée'))+' · '+quantity(rows.size,' compatible(s) · ')+quantity(count-rows.size,' exclu(s)')+' · '+t('En cache')+' '+hits+' · '+((performance.now()-scanStart)/1000).toFixed(1)+' s')
  }catch(e){status(t(String(e)))}
  finally{
    cancelAnimationFrame(paint)
    $('scanFeed').hidden=true
    $('scanNames').replaceChildren()
    $('emptyTitle').textContent=t('Aucune vidéo trouvée')
    $('emptyText').textContent=t('Vérifiez le chemin ou choisissez un autre dossier.')
    lock(false)
    if(!scanned||!scanComplete)studioNotice($('status').textContent)
  }
}
async function pick(file=false){
  if(busy)return
  lock(true,false)
  let folder
  try{folder=await invoke('choose',{file})}catch(e){status(t(String(e)))}finally{lock(false)}
  if(folder)await acceptSources([folder],file)
}
function scoreText(result){
  return result.metric==='VMAF'?'VMAF '+result.score.toFixed(2):'SSIM '+result.score.toFixed(3)
}
function forecastLines(c){
  return Object.entries(c.forecasts).map(([name,f])=>name.toUpperCase()+' · Q'+f.quality+' · ≈ '+bytes(f.estimated)+' · SSIM ≈ '+f.ssim.toFixed(4)).join('\n')
}
function estimateText(result,video){
  if(result.calibration?.forecasts)return t(result.state)+' · '+result.mode.toUpperCase()+'\n'+forecastLines(result.calibration)
  if(result.remux)return t('Remux · taille indicative')+' · '+bytes(video.size)
  const gain=Math.round((1-result.estimated/video.size)*100)
  const quality=result.capped?t('Débit cible'):'Q'+result.quality
  return t(result.state)+' · '+result.mode.toUpperCase()+' · '+quality+'\n≈ '+bytes(result.estimated)+' ('+(gain>0?'−':gain<0?'+':'')+Math.abs(gain)+' %)\n'+scoreText(result)+' · '+quantity(result.segments,' extrait(s)')+(result.elapsed&&result.metric!=='VMAF'?' · ≈ '+duration(Math.ceil(result.elapsed)):'')
}
async function start(estimateOnly=false,incoming=null,confirmed=false,space=null){
  if(busy||(!incoming&&$('start').disabled))return
  if(!incoming&&$('resourceMode').value==='calibrated'&&!useCalibration()){status(t('Tester les performances'));return}
  if(!settingsValid())return
  const items=incoming||selected()
  const ids=items.map(r=>r.video.id)
  const opts=incoming?watchMode.options:options()
  const replaceOriginals=confirmed&&!incoming&&!estimateOnly&&!watchMode&&!output&&replacingFiles()
  if(confirmed&&!replaceOriginals)return
  const permanent=replaceOriginals&&permanentMode()
  const backupDir=replaceOriginals&&!permanent?backupBase:null
  const expiry=replaceOriginals&&!permanent?Number($('expiry').value):0
  if(!estimateOnly){clearBatchResult();finishedCopies=[];$('compareCopy').hidden=true}
  const sleep=$('sleepAfter').checked
  const shutdown=!estimateOnly&&!incoming&&!watchMode&&($('shutdown').checked||sleep)
  if(!estimateOnly)$('sleepAfter').checked=false
  if(!estimateOnly)$('shutdown').checked=false
  const job=estimateOnly?{pending:[],errors:[],failures:0}:createSession(items,opts,replaceOriginals)
  if(!estimateOnly)resetReplacement()
  if(permanent)job.permanent=true
  let endGuard=()=>{}
  const taskStarts=new Map(),liveRates=new Map()
  const active=new Map(),speeds=new Map()
  const pending=new Set(job.pending)
  const started=Date.now()
  const recordVolumes=(history,updated)=>{
    const volumes=new Map((history||[]).map(d=>[d.volume,d]))
    for(const disk of updated){
      const path=Array.isArray(disk.path)?disk.path[0]:disk.path
      volumes.set(disk.volume,{volume:disk.volume,path,free:disk.free})
    }
    return [...volumes.values()]
  }
  const diskSnapshot=async()=>await invoke('storage',{ids,options:opts,output,replaceOriginals,permanent,backupDir}).catch(()=>[])||[]
  const work=new Map(items.map(({video:v})=>[v.id,outputWork(v,opts)]))
  const totalWork=[...work.values()].reduce((s,w)=>s+w,0)
  let completedWork=0,forecast=0,attention=0
  for(const {state} of items){if(!estimateOnly)delete state.dataset.failed;state.render=null;state.textContent=t('En attente');state.classList.remove('error')}
  let lastSave=0
  const checkpoint=()=>{if(estimateOnly)return;job.pending=[...pending];persist();lastSave=Date.now()}
  diskBlocked=paused=false
  $('pause').textContent=t('Pause')
  const onEvent=new Channel()
  let done=0, saved=0, failures=0, copies=0, skipped=0
  lock(true);$('pause').hidden=false;progress.value=0;status(t('Préparation…'))
  onEvent.onmessage=({id,result,mode,pct,speed,diskFull})=>{
    if(diskFull){
      diskBlocked=paused=true
      $('pause').textContent=t('Reprendre')
      status(t('Espace disque insuffisant')+' · '+t('Pause'))
      return
    }
    if(!taskStarts.has(id))taskStarts.set(id,Date.now())
    if(result)liveRates.delete(id)
    else liveRates.set(id,mode.startsWith('Vérification ·')?t('Vérification')+mode.slice('Vérification'.length):mode.toUpperCase())
    if(!result&&speed>0&&Number.isFinite(speed))speeds.set(id,speed)
    else speeds.delete(id)
    const {state,video}=rows.get(id)
    if(result?.estimate)state.dataset.prediction='true'
    else delete state.dataset.prediction
    state.classList.toggle('error',result?.state==='Erreur')
    if(result){
      const trials=result.checks?.length?result.checks:result.trials
      state.title=trials?.map(x=>'Q'+x.quality+' · VMAF '+(x.vmaf??x.score).toFixed(2)+' · '+bytes(x.size??x.estimated)).join('\n')||''
      if(result.calibration){
        const c=result.calibration
        if(c.forecasts)state.title+=forecastLines(c)
        state.title+='\nNVENC / AMF · '+(c.quality?'AMF Q'+c.quality:'NVENC')+(c.predicted?' · ≈ Δ SSIM ':' · Δ SSIM ')+c.ssim_delta.toFixed(4)+' · '+Math.round(c.ratio*100)+' %'+(c.predicted?' · '+t('Prédiction AMD')+' ('+c.neighbors+')':c.cached?' · cache':'')
      }
      if(result.calibrationError)state.title+='\n'+result.calibrationError
      if(result.stageSeconds)state.title+='\n'+stageSummary(result.stageSeconds)
      if(estimateOnly)rememberEstimate(video,result)
      else delete video.projection
      done++
      completedWork+=work.get(id)
      if(result.routing)for(const probe of result.routing.trials)state.title+='\n'+probe.mode.toUpperCase()+' · VMAF '+probe.score.toFixed(2)+' → Q'+probe.quality+' · ≈ '+bytes(probe.bytes)+' · '+Math.round(probe.seconds)+' s'
      const learning=result.analysis||result
      if(learning.neighbors)state.title+='\n'+t('Confiance')+' '+Math.round(100*learning.confidence)+' % · n = '+learning.neighbors+' · Δ VMAF '+learning.bias.toFixed(2)
      if(estimateOnly&&!opts.transform.min_vmaf)forecast+=result.elapsed||0
      if(!estimateOnly&&result.audit?.risk){
        attention++
        job.audits??=[]
        job.audits.push({name:video.name,audit:result.audit})
      }
      if(!estimateOnly&&result.state==='Erreur')state.dataset.failed='true'
      active.delete(id)
      if(!['Arrêté','Erreur'].includes(result.state))pending.delete(signature(video))
      if(result.saved!=null){
        if(job.sourceBytes!=null||!job.copies)job.sourceBytes=(job.sourceBytes||0)+video.size
        if(!result.replacement&&!result.permanent){finishedCopies.push({id:video.id,name:video.name});$('compareCopy').hidden=false}
        job.metrics??={}
        const metric=job.metrics[result.mode]??={count:0,saved:0,seconds:0}
        metric.count++;metric.saved+=result.saved;metric.seconds+=result.wallSeconds??(Date.now()-taskStarts.get(id))/1000
        if(result.stageSeconds){
          metric.stages??={}
          for(const [key,value] of Object.entries(result.stageSeconds))metric.stages[key]=(metric.stages[key]||0)+value
        }
        metric.media=(metric.media||0)+video.seconds
        job.saved+=result.saved
        job.copies++
      }
      if(result.state==='Erreur'){
        job.failedKeys=[...new Set([...(job.failedKeys||[]),signature(video)])]
        job.failures++
        job.errors.unshift(video.name+' · '+result.error)
        job.errors.length=Math.min(10,job.errors.length)
      }
      if(result.permanent){
        recordPath(job,video.source,result.output)
        markChanged(video.source,result.output)
      }
      if(result.replacement){
        const receipt=result.replacement
        if([7,15,30].includes(expiry))receipt.recycleAt=Date.now()+expiry*86400000
        job.replacements.push(receipt)
        recordPath(job,receipt.source,receipt.target)
        markChanged(receipt.source,receipt.target)
      }
      if(result.permanent||result.replacement||Date.now()-lastSave>=500)checkpoint()
      if(result.saved!=null){saved+=result.saved;copies++}
      if(result.state==='Erreur') failures++
      if(estimateOnly&&result.estimate){
        saved+=result.expectedSaving
        if(result.accepted??(result.expectedSaving>0))copies++
      }else if(result.state!=='Arrêté'&&result.state!=='Erreur'&&result.saved==null)skipped++
      state.render=()=>{
        if(estimateOnly&&result.estimate){
          state.textContent=estimateText(result,video)
        }else if(result.state==='Erreur')state.textContent=t(result.error)
        else if(result.saved!=null){
          state.textContent=(result.replacement||result.permanent?t('Remplacé')+' · ':'')+(result.decoder&&result.decoder!=='—'?result.decoder+(result.cudaResize?' + scale_cuda':'')+' → ':'')+result.mode.toUpperCase()+(result.verifier&&result.verifier!=='—'?' · '+t('Vérification')+' '+result.verifier:'')+(result.timestampsFixed?' · DTS +1':'')+' · '+(result.saved<0?'+':'−')+bytes(Math.abs(result.saved))+' ('+Math.round(100*Math.abs(result.saved)/video.size)+' %)'+(result.analysis?'\nQ'+result.quality+' · '+(result.vmaf!=null?'VMAF '+result.vmaf.toFixed(2)+' · '+(result.checks?.find(c=>c.quality===result.quality)?.device||''):(result.analysis.metric==='VMAF'?'≈ ':'')+scoreText(result.analysis)):'')
          recordAudit(state,video,result.audit)
        }else{
          state.textContent=t(result.state)+(result.state==='Gain insuffisant'?' · '+result.minGain+' %':'')+(result.score?'\n'+scoreText(result):'')
        }
      }
      state.render()
    }else{
      state.textContent=['Analyse','Vérification'].includes(mode)?t(mode)+' · '+Math.floor(pct)+' %':mode.toUpperCase()+' · '+Math.floor(pct)+' %'
      if(mode.startsWith('Vérification ·'))state.textContent=t('Vérification')+mode.slice('Vérification'.length)
      if(mode.startsWith('VMAF ·'))state.textContent=mode+'…'
      active.set(id,pct)
    }
    if(speeds.has(id))state.textContent+=' · '+speed.toFixed(2)+'×'
    const completed=completedWork+[...active].reduce((sum,[key,p])=>sum+work.get(key)*p/100,0)
    progress.value=100*completed/totalWork
    const elapsed=(Date.now()-started)/1000
    const eta=(!opts.transform.min_vmaf||done>=2)&&elapsed>4&&completed>0?Math.ceil(elapsed*(totalWork-completed)/completed):0
    if(!diskBlocked)status((paused?t('Pause demandée · '):'')+done+' / '+ids.length+t(' terminés · ')+active.size+t(' en cours · ')+bytes(saved)+t(' de gain')+(liveRates.size&&!paused?' · '+[...liveRates].map(([key,label])=>label+(speeds.has(key)?' '+speeds.get(key).toFixed(2)+'×':'')).join(' / '):'')+(eta&&!paused?' · ≈ '+Math.floor(eta/60)+' min '+eta%60+t(' s restantes'):''))
    
  }
  try{
    if(!estimateOnly){
      const before=recordVolumes([],space??await diskSnapshot())
      job.spaceBefore=recordVolumes(before,job.spaceBefore||[])
      if($('stop').disabled){status(t('Arrêté'));return}
    }
    if(!estimateOnly&&!incoming){
      await queueWrite
      while(!insideWindow()&&!$('stop').disabled){
        status(t('Planifié')+' · '+$('fromHour').value)
        await new Promise(resolve=>setTimeout(resolve,1000))
      }
      if($('stop').disabled)return
    }
    if(!estimateOnly)endGuard=guardBatch()
    const stopped=await invoke('compress',{ids,options:{...opts,transform:{...opts.transform,output}},estimateOnly,shutdown,replaceOriginals,permanent,backupDir,quiet:['quiet','adaptive','eco'].includes($('resourceMode').value),onEvent})
    if(!estimateOnly)job.spaceAfter=recordVolumes(job.spaceAfter,await diskSnapshot())
    if(!estimateOnly&&!stopped&&!replaceOriginals)sendNotice(t(failures||attention?'À vérifier':'Conversion terminée')+' · '+quantity(copies,' copie(s) · ')+quantity(failures,' erreur(s)')+(attention?' · '+t('Changements constatés')+' '+attention:''))
    if(replaceOriginals&&!stopped)sendNotice(t(permanent?'Remplacer définitivement':'Remplacer avec sauvegarde')+' · '+copies+' · '+quantity(failures,' erreur(s)'))
    if(shutdown&&!stopped&&!failures&&copies>0&&done===ids.length)powerCountdown(sleep)
    const action=estimateOnly?t('Estimation'):t('Conversion')
    if(estimateOnly){
      const timing=forecast?' · ≈ '+duration(Math.ceil(forecast))+' '+t('en série'):''
      const report=quantity(copies,' recommandée(s) · Gain estimé ')+bytes(saved)+t(' · Aucune copie créée')
      status((stopped?t('Arrêté'):action)+' · '+report+timing+' · '+quantity(failures,' erreur(s)'))
    }else status(batchSummary(copies,skipped,failures,saved,stopped,replaceOriginals,permanent))
  }catch(e){status(t(String(e)));if(!estimateOnly)sendNotice(t('À vérifier')+' · '+t('Erreur'))}finally{
    for(const {state} of items)if(!state.render){state.render=()=>{state.textContent=t('À reprendre')};state.render()}
    endGuard();checkpoint();await queueWrite
    lock(false)
    if(!incoming&&inStudio()&&!estimateOnly)showBatchResult(copies,replaceOriginals,permanent)
    else if(!incoming)studioNotice($('status').textContent)
  }
}
$('pick').onclick=$('browse').onclick=()=>pick(false)
$('pickFile').onclick=$('browseFile').onclick=()=>pick(true)
$('path').oninput=()=>{explicitPaths=null;filesMode=false;refresh()}
document.addEventListener('keydown',e=>{
  if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='o'){
    e.preventDefault()
    if(!busy&&!watchMode&&!$('panel').open)pick(!e.shiftKey)
  }
})
async function onMediaDrop({payload}){
  const blocked=busy||watchMode||$('panel').open||!$('preferences').hidden
  $('dropZone').hidden=!!blocked||!['enter','over'].includes(payload.type)
  if(payload.type!=='drop'||!payload.paths?.length)return
  if(blocked){
    if(watchMode&&!busy)status(t('Désactive la surveillance avant de changer de source.'))
    return
  }
  await acceptSources(payload.paths,false)
}
window.dropReady=window.__TAURI__.webview.getCurrentWebview().onDragDropEvent(onMediaDrop)
  .then(()=>true).catch(()=>{status(t('Glisser-déposer indisponible'));return false})
document.querySelector('form').onsubmit=e=>{e.preventDefault();if(!explicitPaths)$('path').value=cleanedPath($('path').value);scan()}
$('all').onchange=()=>{for(const r of visibleRows())r.box.checked=$('all').checked;filterLibrary()}
$('smart').onclick=()=>{for(const r of visibleRows())r.box.checked=r.video.recommended;filterLibrary()}
$('start').onclick=reviewBatch
$('estimate').onclick=()=>start(true)
$('stop').onclick=async()=>{ if(watchMode)disarmWatch(); $('stop').disabled=true;status(t('Arrêt en cours…'));try{await invoke('cancel')}catch(e){status(t(String(e)));$('stop').disabled=false} }
$('open').onclick=openCopies
let engineInfo=null,engineFailure='',pendingSource=null
function renderHealth(){
  const health=$('health')
  const ready=!!engineInfo
  health.className=ready?'local ready':engineFailure?'local failed':'local'
  health.title=ready?'FFmpeg '+engineInfo.ffmpeg+' · FFprobe '+engineInfo.ffprobe:t('Moteur vidéo')
  $('dependencyWarning').hidden=ready||!engineFailure
  $('dependencyWarning').querySelector('span').textContent=t('Le moteur vidéo est introuvable.')
}
function detected(info){
  engineInfo=info
  engineFailure=''
  renderHealth()
}
async function checkRuntime(){
  try{
    const info=await invoke('runtime')
    if(!info?.ffmpeg||!info?.ffprobe)throw Error('FFmpeg / FFprobe')
    detected(info)
    return true
  }catch(e){
    engineInfo=null
    engineFailure=String(e)||'FFmpeg / FFprobe'
    renderHealth()
    return false
  }
}
async function beginWorkspace(){
  await readQueue()
  await recycleExpired()
  const [ready,folder]=await Promise.all([engineReady,invoke('initial_folder').catch(e=>{status(t(String(e)));return null})])
  if(folder&&!busy&&!$('path').value)pendingSource=()=>scan([folder],false)
  if(ready)await resumeSource()
  else if(!$('panel').open&&!busy)toolsPanel()
}
async function resumeSource(){
  const resume=pendingSource
  pendingSource=null
  if(resume&&!busy)await resume()
}
$('health').onclick=async()=>{$('appMenu').click();await engineReady;toolsPanel()}
$('total').textContent='0'+t(' fichiers')
const languageReady=setupLanguage()
async function installEngine(){
  try{
    const info=await invoke('install_engine')
    if(!info?.ffmpeg||!info?.ffprobe)throw 'Installation impossible'
    detected(info)
    return true
  }catch(e){
    engineFailure=String(e)
    renderHealth()
    return false
  }
}
async function prepareEngine(){
  if(await checkRuntime())return true
  const warning=$('dependencyWarning')
  warning.setAttribute('role','status')
  warning.querySelector('span').textContent=t('Installation de FFmpeg et FFprobe depuis GitHub…')
  $('helpTools').hidden=true
  const progress=element('progress','',warning)
  progress.setAttribute('aria-label',warning.querySelector('span').textContent)
  try{return await installEngine()}
  finally{
    progress.remove()
    $('helpTools').hidden=false
    warning.setAttribute('role','alert')
    renderHealth()
  }
}
const engineReady=languageReady.then(prepareEngine)
setupWatch()
setupWorkspace()
setupProfiles()
setupWorkflows()
setupLibrary()
setupSessions();setupAutomation()
setupDesktop()
setupServices()
setupAdvisor()
setupStudio()
refresh()
window.initialScan=beginWorkspace().catch(e=>status(t(String(e))))
