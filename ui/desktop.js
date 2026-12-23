const removedItems=new Set()
function queueKey(v){return JSON.stringify([v.source||v.name,v.modified,v.size])}
// Desktop-only actions stay separate from the reusable encoding options.
function queueState(){
  const available=!!scanned&&scanned===$('path').value
  $('queue').hidden=!available||!rows.size
  $('append').hidden=!available
  $('queue').disabled=$('append').disabled=busy||!!watchMode
  $('retry').hidden=busy||!available||!!watchMode||!Array.from(rows.values()).some(r=>r.state.dataset.failed)
  $('goQueue').disabled=!!watchMode
  $('goStats').disabled=!rows.size
  $('goPreview').disabled=!selected().length
  $('goProfiles').disabled=!!watchMode
}
async function acceptSources(paths,files){
  if($('append').getAttribute('aria-pressed')==='true'&&scanned&&scanned===$('path').value){
    $('append').setAttribute('aria-pressed','false')
    const inputs=[...new Set([...(explicitPaths||[scanned]),...paths])]
    const focus=studio.current&&queueKey(studio.current.video)
    const previous=new Map(catalog.map((r,i)=>[queueKey(r.video),{
      index:i,checked:r.box.checked,playhead:r===studio.current?studio.point:r.playhead
    }]))
    await scan(inputs,false,true)
    if(!scanned)return
    const added=new Set(paths)
    for(const item of [...catalog]){
      const key=queueKey(item.video)
      if(added.has(item.video.source))removedItems.delete(key)
      if(removedItems.has(key))removeRow(item)
      else if(previous.has(key)){
        item.box.checked=previous.get(key).checked
        item.playhead=previous.get(key).playhead
        if(key===focus&&inStudio())studio.requested=item
      }
    }
    catalog.sort((a,b)=>(previous.get(queueKey(a.video))?.index??Infinity)-(previous.get(queueKey(b.video))?.index??Infinity))
    if(studio.current&&studio.requested===studio.current&&studio.current.playhead!=null){
      studio.point=studio.current.playhead
      showOriginal()
    }
    manualOrder()
  }else await scan(paths,files)
}
function removeRow(item){
  removedItems.add(queueKey(item.video))
  item.row.remove()
  const img=item.row.querySelector('img')
  if(img){thumbnails.unobserve(img);pendingImages.delete(img)}
  rows.delete(item.video.id);catalog.splice(catalog.indexOf(item),1);count--
  status(t('Vidéos à convertir')+' · '+quantity(count,' fichier(s)'))
}
function manualOrder(){
  $('sort').value='manual'
  filterLibrary(true)
}
function organize(){
  panel(t('Vidéos à convertir'))
  const sources=element('div','',$('details'),'sources')
  for(const [name,file] of [['Choisir une vidéo',true],['Choisir un dossier',false]]){
    element('button','+ '+t(name),sources).onclick=async()=>{
      $('panel').close()
      $('append').setAttribute('aria-pressed','true')
      await pick(file)
      $('append').setAttribute('aria-pressed','false')
    }
  }
  element('p',t('Le changement d’ordre concerne toute la file. Retirer un élément conserve le fichier.'))
  const list=element('div','',$('details'),'queueList')
  const redraw=()=>{
    list.replaceChildren()
    const videos=catalog.filter(r=>!r.video.error)
    for(const [i,item] of videos.entries()){
      const line=element('div','',list,'split')
      const info=element('div','',line)
      element('strong',(i+1)+' · '+item.video.name,info)
      element('small',bytes(item.video.size)+' · '+item.state.textContent,info)
      const move=delta=>{
        const other=videos[i+delta]
        if(!other)return
        const a=catalog.indexOf(item),b=catalog.indexOf(other)
        catalog[a]=other;catalog[b]=item
        manualOrder();redraw()
        list.children[i+delta]?.scrollIntoView({block:'nearest'})
      }
      for(const [delta,symbol,label] of [[-1,'↑','Monter'],[1,'↓','Descendre']]){
        const btn=element('button',symbol,line)
        btn.setAttribute('aria-label',t(label))
        btn.disabled=!videos[i+delta]
        btn.onclick=()=>move(delta)
      }
      element('button',t('Retirer'),line).onclick=()=>{
        removeRow(item)
        filterLibrary()
        redraw()
        if(!rows.size)$('panel').close()
      }
    }
  }
  redraw()
}
const revealFor=id=>invoke('reveal',{id,output}).catch(e=>status(t(String(e))))
function openCopies(){
  if(output||!explicitPaths||explicitPaths.length===1)return revealFor(null)
  panel(t('Voir les copies'))
  const paths=new Map()
  for(const {video} of rows.values())paths.set(video.origin||scanned,video.id)
  for(const [path,id] of paths){
    element('button',outputPath(path),$('details'),'link').onclick=()=>{$('panel').close();revealFor(id)}
  }
}
function powerCountdown(sleep=false){
  panel(t(sleep?'Mettre en veille après la conversion':'Éteindre après la conversion'))
  const countdown=element('h2','')
  const cancel=element('button',t('Annuler'),$('details'),'accent')
  const deadline=Date.now()+60000
  const stop=()=>{
    clearInterval(timer)
    $('panel').removeEventListener('close',stop)
    invoke('power',{confirm:false}).catch(()=>{})
    status(t('Arrêt annulé'))
  }
  const tick=()=>{
    if(!$('panel').open||!countdown.isConnected)return stop()
    const seconds=Math.ceil((deadline-Date.now())/1000)
    countdown.textContent=seconds+' s'
    if(seconds>0)return
    clearInterval(timer)
    $('panel').removeEventListener('close',stop)
    $('panel').close()
    invoke('power',{confirm:true,sleep}).catch(e=>status(t(String(e))))
  }
  const timer=setInterval(tick,250)
  $('panel').addEventListener('close',stop,{once:true})
  cancel.onclick=()=>$('panel').close()
  cancel.focus()
  tick()
}
function toolsPanel(){
  const info=engineInfo
  panel(t(info?'Moteur vidéo':'Préparer la conversion'))
  const area=element('div','',$('details'),'engineSetup')
  if(info){
    element('strong',t('Prêt pour l’analyse'),area)
    element('p',$('health').title,area)
    if(info.portable)element('small','Portable · FrameTuckData',area)
    if(info.directory)element('small',info.directory,area)
  }else{
    element('p',t('Choisissez le dossier contenant FFmpeg et FFprobe pour les utiliser sans téléchargement.'),area)
    const reason=element('p',t(Object.hasOwn(messages,engineFailure)?engineFailure:'Installation impossible'),area,'error')
    reason.id='installReason'
    const auto=element('button',t('Réessayer l’installation'),area,'accent')
    auto.id='installEngine'
    auto.onclick=()=>run(false,true)
    const get=element('button',t('Télécharger FFmpeg'),area,'link')
    get.id='downloadTools'
    get.onclick=()=>invoke('download_tools').catch(()=>{error.textContent='https://ffmpeg.org/download.html';error.hidden=false})
    element('small','ffmpeg.org',area)
  }
  const install=element('div','',area,'engineLocation')
  const folderTip=t('Sélectionnez un dossier de confiance contenant FFmpeg et FFprobe.')
  element('p',info?folderTip:t('Extrayez l’archive, puis sélectionnez le dossier obtenu ou son sous-dossier bin.'),install)
  const remember=element('label','',install)
  const box=element('input','',remember)
  box.type='checkbox'
  box.id='rememberTools'
  box.checked=!!info?.remembered
  remember.append(t('Mémoriser ce dossier sur cet ordinateur'))
  const buttons=element('div','',install,'engineActions')
  const pick=element('button',t('Choisir un dossier'),buttons)
  pick.id='chooseTools'
  const retry=element('button',t(info?'Réinitialiser':'Vérifier à nouveau'),buttons,'link')
  retry.id='retryTools'
  const error=element('p','',area,'error')
  error.id='engineError'
  error.hidden=true
  const more=element('details','',area)
  element('summary',t('Diagnostic'),more)
  if(!info)element('small',folderTip,more)
  const log=element('small',engineFailure,more)
  more.hidden=!engineFailure
  const run=async (choose,automatic=false)=>{
    if(busy)return
    error.hidden=true
    const controls=[...area.querySelectorAll('button,input'),$('close')]
    controls.forEach(b=>b.disabled=true)
    const prevent=e=>e.preventDefault()
    $('panel').addEventListener('cancel',prevent)
    lock(true,false)
    let success=false
    try{
      if(automatic){
        const reason=$('installReason')
        reason.textContent=t('Installation de FFmpeg et FFprobe depuis GitHub…')
        reason.classList.remove('error')
        if(!await installEngine()){
          reason.classList.add('error')
          reason.textContent=t(Object.hasOwn(messages,engineFailure)?engineFailure:'Installation impossible')
          log.textContent=engineFailure
          more.hidden=false
          return
        }
      }else if(choose||info){
        const result=await invoke('configure_tools',{reset:!choose,remember:box.checked})
        if(!result)return
        detected(result)
      }else if(!await checkRuntime())throw Error(engineFailure)
      success=true
    }catch(e){
      if(info&&!choose){
        await checkRuntime()
        if(!engineInfo){toolsPanel();return}
      }
      error.textContent=t('Vérifiez que les deux programmes sont installés et réessayez.')
      error.hidden=false
      log.textContent=String(e)
      more.hidden=false
    }finally{
      $('panel').removeEventListener('cancel',prevent)
      controls.forEach(b=>b.disabled=false)
      lock(false)
    }
    if(success){
      $('panel').close()
      status(t('Prêt pour l’analyse'))
      await resumeSource()
    }
  }
  pick.onclick=()=>run(true)
  retry.onclick=()=>run(false)
}
function setupDesktop(){
  $('shutdown').checked=false
  setupReplacement()
  $('queue').onclick=organize
  $('append').onclick=()=>{
    const active=$('append').getAttribute('aria-pressed')!=='true'
    $('append').setAttribute('aria-pressed',String(active))
    status(t(active?'Ajouter à la file':'Prêt pour l’analyse'))
  }
  $('retry').onclick=()=>{
    $('filter').value='all';$('sourceCodec').value=$('search').value=''
    for(const item of rows.values())item.box.checked=!!item.state.dataset.failed
    filterLibrary()
    reviewBatch()
  }
  $('helpTools').onclick=()=>toolsPanel()
  for(const [id,action] of Object.entries({
    goSetup:setupGuide,goCommand:showCommand,goBackups:()=>backupManager(),goSupport:diagnosticReport,goUpdates:updatePanel,
    goQueue:()=>scanned?organize():setStudio(false),
    goPreview:()=>inspectFrame(selected()[0].video),
    goStats:showStats,goProfiles:manageProfiles,
    about:()=>{
      panel('FrameTuck 1.27.0')
      element('p','© 2026 FrameTuck contributors · MIT')
      element('p',t('Historique local')+' · '+t('Sauvegardes'))
      element('small','FFmpeg / FFprobe · ffmpeg.org')
      element('small','Ctrl / ⌘ + O · '+t('Choisir une vidéo'))
      element('small','Ctrl / ⌘ + Shift + O · '+t('Choisir un dossier'))
      element('small','Ctrl / ⌘ + , · '+t('Préférences'))
    }
  }))$(id).onclick=()=>{$('appMenu').click();action()}
  const appearance=matchMedia('(prefers-color-scheme: light)')
  const apply=()=>{
    const theme=$('theme').value
    document.documentElement.classList.toggle('light',theme==='light'||theme==='system'&&appearance.matches)
    const simple=$('layout').value==='simple'
    if(simple)$('videoTab').click()
    document.body.classList.toggle('simple',simple)
    if(simple)$('shutdown').checked=false
  }
  for(const id of ['theme','layout']){
    try{
      const value=localStorage.getItem('frametuck.'+id)
      if([...$(id).options].some(o=>o.value===value))$(id).value=value
    }catch{}
    $(id).onchange=()=>{
      try{localStorage.setItem('frametuck.'+id,$(id).value)}catch{}
      apply()
    }
  }
  appearance.addEventListener('change',apply)
  apply()
}
function profileExchange(){
  const line=element('div','',$('details'),'split')
  const file=element('input','',line)
  file.type='file';file.accept='.ftprofile,.json';file.hidden=true
  file.id='importProfile'
  element('button',t('Importer')+' · .ftprofile / JSON',line).onclick=()=>file.click()
  file.onchange=async()=>{
    try{
      const data=file.files[0]
      if(!data||data.size>16384)throw Error('16 KiB')
      const profile=await invoke('validate_profile',{raw:await data.text()})
      if(profiles.some(p=>normalize(p.name)===normalize(profile.name)))return element('p',t('Choisissez un nom unique.'))
      if(storeProfiles([...profiles,profile])){
        $('preset').value=String(profiles.length-1)
        $('preset').onchange()
        $('panel').close()
      }
    }catch(e){if(line.isConnected)element('p',t('Profil invalide')+' · '+String(e).replace(/^Profil invalide · /,''),$('details'),'error')}
    finally{file.value=''}
  }
  const save=element('button',t('Exporter')+' · .ftprofile',line)
  save.id='exportProfile'
  save.onclick=async()=>{
    const name=$('profileName').value.trim()||$('preset').selectedOptions[0].textContent
    const raw=profilePayload(name)
    save.disabled=true
    try{
      const path=await invoke('export_profile',{raw})
      if(path)element('small',path)
    }catch(e){element('p',t(String(e)),$('details'),'error')}
    finally{save.disabled=false}
  }
}
