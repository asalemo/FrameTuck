// Keep queue history in the current WebView profile. Watching is session-only.
const storageKey='squeeze.sessions.v1'
let conflicted=false
let sessions=[],storageWarning='',resumeKey=null,paused=false,diskBlocked=false
function loadSessions(){
  try{
    const entries=JSON.parse(localStorage.getItem(storageKey)||'[]')
    if(!Array.isArray(entries))throw Error()
    sessions=entries.filter(j=>Array.isArray(j?.pending)&&j.options&&typeof j.folder==='string')
  }catch{storageWarning=t('Historique local indisponible.')}
}
loadSessions()
window.addEventListener('storage',e=>{
  if(e.key!==storageKey)return
  if(busy){conflicted=true;storageWarning=t('Historique modifié dans une autre fenêtre. Sauvegarde suspendue.');return}
  loadSessions()
  updateHistory()
})
function persist(){
  if(conflicted)return
  const retained=sessions.filter(j=>!j.pending.length&&!j.replacements?.some(activeReceipt)).slice(0,40)
  sessions=sessions.filter(j=>j.pending.length||j.replacements?.some(activeReceipt)||retained.includes(j))
  saveQueue()
  try{
    localStorage.setItem(storageKey,JSON.stringify(sessions))
    storageWarning=''
  }catch{storageWarning=t('Sauvegarde locale impossible. Reprise non garantie.')}
  updateHistory()
}
function updateHistory(){
  const n=sessions.filter(j=>j.pending.length).length
  $('restore').hidden=!n
  $('restore').textContent=locale==='fr'?quantity(n,' conversion(s) à reprendre'):quantity(n,' lot(s) à reprendre')
  $('history').classList.toggle('pending',!!n)
}
function options(){
  return {transform:{...(!$('gpuPolicyRow').hidden?{gpu_policy:$('gpuPolicy').value,...(['matched','predict'].includes($('gpuPolicy').value)?{no_learning:!$('learning').checked}:{})}:{}),...($('target').value||+$('threshold').value<180?{}:{min_vmaf:+$('threshold').value-100,vmaf_mode:$('vmafMode').value,vmaf_device:$('vmafDevice').value,no_learning:!$('learning').checked}),...(!$('decodeOption').hidden&&$('hwDecode').checked?{hw_decode:true}:{}),...($('extra').value.trim()?{extra:$('extra').value.trim()}:{}),workers:+$('workers').value,threads:+$('threads').value,fps:+$('fps').value,crop:$('crop').value,decimal:$('unit').value==='MB',exact:$('exact').checked},speed:$('speed').value,minGain:+$('minGain').value,engine:$('engine').value,limit:+$('limit').value,format:$('format').value,quality:+$('quality').value,codec:$('codec').value,target:+$('target').value,threshold:$('target').value||+$('threshold').value>=180?0:+$('threshold').value,tracks:{audio:$('audio').value,sound:$('audio').value==='none'?'copy':$('sound').value,subtitles:$('subtitles').value}}
}
const signature=v=>JSON.stringify([v.name,v.size,v.modified])
function panel(title){
  $('heading').textContent=title
  $('details').replaceChildren()
  $('panel').showModal()
}
function element(tag,text,parent=$('details'),cls=''){
  const node=document.createElement(tag)
  node.textContent=text
  node.className=cls
  parent.append(node)
  return node
}
function showHistory(){
  panel(t('Historique local'))
  element('p',t('Seuls les chemins, réglages et résultats sont mémorisés sur cet appareil. Les gains sont potentiels tant que les originaux existent.'))
  if(sessions.length)element('button',t('Sauvegardes')).onclick=()=>backupManager()
  if(!sessions.length)element('p',t('Aucun traitement enregistré.'))
  for(const job of sessions){
    const line=element('div','',$('details'),'split')
    const info=element('div','',line)
    element('strong',job.folder,info)
    if(job.output)element('small',t('Dossier de sortie')+' · '+outputPath(job.output),info)
    element('small',new Date(job.at).toLocaleString(locale)+' · '+(job.recovered?t('Sauvegardes'):profileSummary(job.options)),info)
    if(job.replace)element('small',t(job.permanent?'Remplacer définitivement':'Remplacer avec sauvegarde'),info)
    element('small',quantity(job.copies,job.replace?' fichier(s)':' copie(s) · ')+(job.replace?' · ':'')+sizeChange(job.saved||0)+' · '+quantity(job.pending.length,' restant(s) · ')+quantity(job.failures,' erreur(s)'),info)
    if(job.audits?.length){
      const recorded=element('details','',info,'backups')
      element('summary',t('Changements constatés')+' · '+job.audits.length,recorded)
      for(const entry of job.audits){
        element('b',entry.name,recorded)
        renderAudit(entry.audit,recorded)
      }
    }
    recoveryList(job,info)
    savingsChart(job,info)
    if(job.errors?.length){
      const detail=element('details','',info)
      element('summary',t('Dernières erreurs'),detail)
      for(const error of job.errors)element('small',error,detail)
    }
    if(job.failedKeys?.some(k=>job.pending.includes(k))){
      const retry=element('button',t('Réessayer les échecs'),line)
      retry.disabled=busy||!!watchMode
      retry.onclick=()=>restoreJob(job,true)
    }
    if(job.pending.length){
      const restore=element('button',t('Restaurer'),line,'accent')
      restore.disabled=busy||!!watchMode
      restore.onclick=()=>restoreJob(job)
    }
    const remove=element('button',t('Oublier'),line)
    remove.disabled=busy
    remove.onclick=()=>{
      if(remove.textContent===t('Oublier')){
        remove.textContent=t('Confirmer')
        if(job.replacements?.some(activeReceipt))element('small',t('Oublier supprime le lien de restauration. Les fichiers restent sur le disque.'),info,'warning')
        return
      }
      sessions=sessions.filter(j=>j!==job)
      if(resumeKey===job.key)resumeKey=null
      persist()
      $('panel').close()
      showHistory()
    }
  }
}
async function restoreJob(job,onlyErrors=false){
  $('panel').close()
  $('path').value=job.folder
  $('preset').value=''
  $('recursive').checked=job.recursive??true
  setOutput(job.output||null)
  applySettings(job.options)
  job.options=options()
  await scan(job.files||[job.folder],job.filesMode??!!job.files)
  if(scanned!==job.folder)return
  const remain=new Set(onlyErrors?job.pending.filter(k=>job.failedKeys.includes(k)):job.pending)
  for(const {box,video} of rows.values())box.checked=remain.has(signature(video))
  resumeKey=job.key
  const order=new Map(job.pending.map((key,i)=>[key,i]))
  catalog.sort((a,b)=>(order.get(signature(a.video))??Infinity)-(order.get(signature(b.video))??Infinity))
  manualOrder()
  refresh()
  const n=selected().length
  status(quantity(n,' fichier(s) restauré(s) · ')+quantity(remain.size-n,' absent(s), modifié(s) ou non analysé(s). ')+(n?t('Cliquez sur Compresser pour reprendre.'):''))
}
function createSession(items,opts,replace=false){
  const previous=sessions.find(job=>job.key===resumeKey)
  const pending=items.map(r=>signature(r.video))
  if(previous && !!previous.permanent===(replace&&permanentMode()) && !!previous.replace===replace && (previous.output||null)===output && JSON.stringify(opts)===JSON.stringify(previous.options)){
    const remaining=new Set(previous.pending)
    if(pending.every(key=>remaining.has(key)))return previous
  }
  const session={replace,replacements:[],at:Date.now(),key:crypto.randomUUID?.()||String(Date.now()),folder:scanned,recursive:$('recursive').checked,output,files:explicitPaths,filesMode,options:opts,pending,copies:0,saved:0,failures:0,errors:[]}
  sessions.unshift(session)
  resumeKey=session.key
  persist()
  return session
}
async function compareParallel(apply=false){
  const video=selected()[0]?.video
  if(!video||busy)return
  const opts=options(),onEvent=new Channel()
  const label=mode=>mode==='dual'?'NVENC + AMF':mode.toUpperCase()
  lock(true)
  progress.removeAttribute('value')
  status(t('Comparer les vitesses de conversion')+' · '+video.name)
  onEvent.onmessage=({mode,jobs,rep})=>status(label(mode)+' × '+jobs+' · '+rep+'/3 · '+video.name)
  try{
    const rows=await invoke('parallel_test',{id:video.id,options:opts,onEvent})
    const best=rows.find(row=>row.recommended&&!row.error)
    if(best&&best.baseline?.busy===false){
      saveCalibration(video,opts,best,rows)
      if(apply===true){$('resourceMode').value='calibrated';resources()}
    }
    panel(t('Comparer les vitesses de conversion'))
    element('p',video.name+' · '+opts.codec.toUpperCase())
    element('p',t('4 copies virtuelles du même extrait. Le réglage conseillé garde au moins 95 % du meilleur débit.'))
    element('p',t('Médiane de 3 essais sur les 150 premières images, démarrage inclus. Vidéo seule, qualité fixe.'))
    const metric=rows.find(r=>r.ms>0)
    if(metric){
      if(metric.verifyVmaf)element('p',t('Contrôle VMAF inclus · sans correction de qualité'))
      const samples=metric.baseline?.nvidia
      element('p',(samples?'NVIDIA · '+samples.map(s=>s.gpu+' %').join(' / ')+' · '+Math.round(samples[1].watts)+' W':'NVIDIA · ?')+' · '+t('Décodage')+' CPU '+(metric.decodeCpuMs??'—')+' ms')
      if(!samples||metric.baseline.busy)element('p',t('Charge inconnue ou élevée · calibration non enregistrée'))
    }
    rows.sort((a,b)=>(a.ms??Infinity)-(b.ms??Infinity))
    for(const row of rows){
      const line=element('div','',$('details'),'split')
      element('strong',(row.mode==='dual'&&row.jobs===3?'2 NVENC + 1 AMF':label(row.mode)+' × '+row.jobs),line)
      if(row.error){
        element('span',t('Erreur'),line,'error').title=row.error
        continue
      }
      element('span',(row.ms/1000).toFixed(2)+' s'+(row.unstable?' · Δ > 25 %':row.overlap?' · '+t('Gain non confirmé'):'')+(row.recommended?' · '+t('Conseillé'):''),line)
      element('button',t('Utiliser'),line,row.recommended?'accent':'').onclick=()=>{
        $('panel').close()
        $('resourceMode').value='manual'
        $('engine').value=row.mode
        $('engine').dispatchEvent(new Event('input',{bubbles:true}))
        if(row.mode==='dual')$('gpuPolicy').value='fixed'
        $('workers').value=String(row.jobs)
        $('workers').dispatchEvent(new Event('input',{bubbles:true}))
      }
    }
    status(t(rows.some(r=>r.recommended)?'Test matériel terminé':'Erreur'))
  }catch(e){status(t(String(e)))}finally{lock(false)}
}
async function compareDecoders(){
  const video=selected()[0]?.video
  if(!video||busy)return
  const opts=options()
  lock(true)
  progress.removeAttribute('value')
  status(t('Comparer les décodeurs')+' · '+video.name)
  try{
    const results=await invoke('decode_test',{id:video.id,options:opts})
    panel(t('Comparer les décodeurs'))
    element('p',video.name+' · '+opts.codec.toUpperCase())
    element('p',t('Médiane de 3 essais sur les 150 premières images, démarrage inclus. Vidéo seule, qualité fixe.'))
    results.sort((a,b)=>(a.ms??Infinity)-(b.ms??Infinity))
    for(const result of results){
      const line=element('div','',$('details'),'split')
      element('strong',result.decoder+' → '+result.mode.toUpperCase(),line)
      if(result.error){
        element('span',t('Erreur'),line,'error').title=result.error
        continue
      }
      element('span',result.ms+' ms',line)
      element('button',t('Utiliser'),line,result===results[0]?'accent':'').onclick=()=>{
        $('panel').close()
        $('engine').value=result.mode
        $('engine').dispatchEvent(new Event('input',{bubbles:true}))
        $('hwDecode').checked=result.hw
        $('hwDecode').dispatchEvent(new Event('input',{bubbles:true}))
      }
    }
    status(t('Test matériel terminé'))
  }catch(e){status(t(String(e)))}finally{lock(false)}
}
async function inspectHardware(){
  lock(true);progress.removeAttribute('value');status(t('Essai de 30 images par encodeur…'))
  try{
    const results=await invoke('diagnostics',{codec:options().codec})
    panel(t('Encodeurs ')+options().codec.toUpperCase())
    element('p',t('Test sur 30 images synthétiques en 720p. Le temps inclut le démarrage de FFmpeg. Il ne prédit pas la vitesse de tout un lot.'))
    const fastest=results.filter(item=>!item.error).sort((a,b)=>a.ms-b.ms)[0]
    for(const result of results){
      const line=element('div','',$('details'),'split')
      element('strong',result.mode.toUpperCase(),line)
      element('span',result.error||t('Opérationnel · ')+result.ms+' ms',line,result.error?'error':'')
      if(!result.error){
        const choose=element('button',t('Utiliser'),line,result===fastest?'accent':'')
        choose.onclick=()=>{
          $('panel').close()
          $('engine').value=result.mode
          $('engine').dispatchEvent(new Event('input',{bubbles:true}))
        }
      }
    }
    status(results.some(r=>r.mode==='cpu')?t('Test matériel terminé'):t('Test interrompu'))
  }catch(e){status(t(String(e)))}finally{lock(false)}
}
function setupSessions(){
  $('close').onclick=()=>$('panel').close()
  $('panel').onclose=()=>{if(!$('panel').open)$('details').replaceChildren()}
  $('history').onclick=$('restore').onclick=showHistory
  $('compareParallel').onclick=compareParallel
  $('compareDecoders').onclick=compareDecoders
  $('diagnostics').onclick=inspectHardware
  $('pause').onclick=async()=>{
    $('pause').disabled=true
    try{
      await invoke('pause',{paused:!paused})
      paused=!paused
      if(!paused)diskBlocked=false
      $('pause').textContent=paused?t('Reprendre'):t('Pause')
      status(paused?t('Pause après les fichiers en cours'):t('Reprise du traitement…'))
    }catch(e){if(busy)status(t(String(e)))}finally{$('pause').disabled=false}
  }
  updateHistory()
}
function trackPanel(video){
  panel(video.name)
  const reveal=element('button',t('Voir les copies'))
  reveal.onclick=()=>{$('panel').close();revealFor(video.id)}
  element('p',videoCodecLabel(video)+' · '+video.w+' × '+video.h+' · '+duration(video.seconds)+' · '+bytes(video.size))
  const tracks=(video.tracks||[]).filter(item=>['audio','subtitle'].includes(item.kind))
  if(!tracks.length)element('p',t('Aucune piste supplémentaire.'))
  for(const item of tracks){
    const row=element('div','',$('details'),'split')
    const info=element('div','',row)
    element('strong','#'+item.index+' · '+(item.kind==='audio'?'Audio':t('Sous-titres'))+' · '+item.language.toUpperCase(),info)
    element('small',[item.codec.toUpperCase(),item.channels?item.channels+' '+t('canaux'):'',item.forced?t('Forcé'):''].filter(Boolean).join(' · '),info)
    const ext=item.kind==='audio'?'MKA':['ass','ssa','subrip','webvtt','mov_text','text'].includes(item.codec)?'SRT':'MKS'
    const extract=element('button',t('Extraire')+' · '+ext,row)
    extract.onclick=async()=>{
      $('panel').close()
      lock(true)
      progress.removeAttribute('value')
      status(t('Extraction en cours…'))
      try{
        const path=await invoke('extract',{id:video.id,index:item.index,output})
        status(t('Piste extraite')+' · '+path)
      }catch(e){status(t(String(e)))}finally{lock(false)}
    }
  }
}

