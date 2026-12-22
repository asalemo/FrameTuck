// The destination belongs to the job, not to the reusable encoding preset.
function outputPath(base){
  if(!base)return '_FrameTuck'
  if(/(?:^|[\\/])_FrameTuck[\\/]?$/i.test(base))return base
  return base.replace(/[\\/]$/,'')+(base.includes('\\')?'\\':'/')+'_FrameTuck'
}
function setOutput(base){
  if(output!==base)clearBatchResult()
  output=base
  $('outPath').textContent=outputPath(base)
  $('outputName').textContent=base?outputPath(base):t('À côté des originaux')
  $('destination').title=t('Dossier de sortie')+' · '+outputPath(base)
  $('resetOutput').hidden=!base
  syncReplacement()
}
function setupWorkspace(){
  setOutput(null)
  const menu=$('preferences')
  function toggle(open){
    menu.hidden=!open
    $('appMenu').setAttribute('aria-expanded',String(open))
    if(open)$('lang').focus()
  }
  $('appMenu').onclick=()=>toggle(menu.hidden)
  document.addEventListener('pointerdown',e=>{
    if(!menu.hidden&&!menu.contains(e.target)&&!$('appMenu').contains(e.target))toggle(false)
  })
  document.addEventListener('keydown',e=>{
    if(e.key==='Escape'&&!menu.hidden){e.preventDefault();toggle(false);$('appMenu').focus()}
    if((e.ctrlKey||e.metaKey)&&e.key===','&&!busy&&!$('panel').open){
      e.preventDefault();toggle(menu.hidden)
    }
  })
  $('health').addEventListener('click',()=>toggle(false))
  menu.addEventListener('focusout',e=>{
    if(e.relatedTarget&&e.relatedTarget!==$('appMenu')&&!menu.contains(e.relatedTarget))toggle(false)
  })
  $('recursive').onchange=()=>{
    if(!busy&&!watchMode&&!filesMode&&scanned&&scanned===$('path').value)scan()
  }
  $('destination').onclick=async()=>{
    if(busy||watchMode)return
    lock(true,false)
    try{
      const path=await invoke('choose',{file:false})
      if(path)setOutput(path)
    }catch(error){status(t(String(error)))}
    finally{lock(false)}
  }
  $('resetOutput').onclick=()=>setOutput(null)
}
function dimensionsText(v){
  return v.w+' × '+v.h+(v.fps?' · '+Math.round(v.fps*100)/100+' fps':'')
}
function riskItem(item){return !!(item.error||item.risk||item.audit?.risk)}
function renderAudit(audit,parent){
  if(!audit)return
  const actions={removed:'Retiré',changed:'Modifié',kept:'Conservé',blocked:'Incompatible',check:'À vérifier'}
  function line(name,action){
    element('small',name+' · '+t(actions[action]),parent,action==='kept'?'':'warning')
  }
  const track=tr=>[tr.language.toUpperCase(),tr.codec.toUpperCase(),tr.channels?tr.channels+' '+t('canaux'):'',tr.forced?t('Forcé'):''].filter(Boolean).join(' · ')
  for(const {before,after,action} of audit.tracks||[]){
    const dest=after&&action==='changed'?' → '+track(after):''
    line('#'+before.index+' '+(before.kind==='audio'?t('Audio'):before.kind==='subtitle'?t('Sous-titres'):before.kind)+' · '+track(before)+dest,action)
  }
  for(const c of audit.chapters||[])line(t('Chapitre')+' '+c.i+' · '+duration(c.at)+(c.end?' – '+duration(c.end):'')+' '+c.title,c.action)
  for(const tag of audit.tags||[])line(t('Métadonnées')+' · '+tag.name,tag.action)
}
function recordAudit(state,video,audit){
  if(!audit?.risk)return
  const action=element('button',t('Changements constatés'),state,'link auditResult')
  action.disabled=busy
  action.onclick=()=>{panel(video.name);renderAudit(audit,$('details'))}
}
async function reviewBatch(){
  if(busy||$('start').disabled||!settingsValid())return
  const opts=options()
  const ids=selected().map(r=>r.video.id)
  lock(true,false)
  const replacing=replacingFiles()&&!output&&!watchMode
  const decision=$('replaceOriginals').value
  let results,space,low,targets
  try{
    if(replacing)targets=await invoke('replacement_plan',{ids,options:opts})
    space=await invoke('storage',{ids,options:opts,output,replaceOriginals:replacing,permanent:replacing&&permanentMode(),backupDir:replacing&&!permanentMode()?backupBase:null})||[]
    low=space.some(x=>x.free==null||x.free<x.budget)
    results=await invoke('impact',{ids,options:opts})
    if(results?.length!==ids.length)throw t('Sélection invalide')
    if(!replacing&&!low&&!opts.target&&!opts.transform.crop&&!opts.transform.fps&&!$('shutdown').checked&&!$('sleepAfter').checked&&!(explicitPaths?.length>1)&&!results.some(riskItem))results=null
  }
  catch(e){
    const reason=String(e)
    const prefix=['Un fichier occupe déjà le chemin de destination.','Deux vidéos auraient le même nom.'].find(key=>reason.startsWith(key))
    status(prefix?t(prefix)+reason.slice(prefix.length):t(reason));return
  }
  finally{lock(false)}
  if(!results)return start(false,null,false,space)
  if(replacing&&targets?.length!==ids.length){status(t('Sélection invalide'));return}
  panel(t(replacing?(permanentMode()?'Remplacer définitivement':'Remplacer avec sauvegarde'):'Avant la conversion'))
  if(replacing){
    element('strong',quantity(ids.length,' fichier(s)'))
    element('p',t('Seules les vidéos vérifiées et plus petites seront remplacées.'),$('details'),'warning')
    if(permanentMode())element('p',t('Sans sauvegarde ni corbeille. Cette action est irréversible.'),$('details'),'warning')
    else{
      if(backupBase)element('p',t('Sauvegardes')+' · '+backupPath(backupBase))
      element('small',t('La sauvegarde occupe de la place jusqu’à sa suppression.'))
      if(+$('expiry').value)element('p',t('Envoyer les sauvegardes à la corbeille')+' · '+new Date(Date.now()+Number($('expiry').value)*86400000).toLocaleDateString(locale)+' · '+t('Au prochain démarrage'))
    }
  }
  for(const disk of space){
    element('small',(Array.isArray(disk.path)?disk.path.join(' · '):disk.path)+' · '+t('Espace libre')+' '+(disk.free==null?'?':bytes(disk.free))+' · '+t('Espace nécessaire estimé')+' '+bytes(disk.budget),$('details'),disk.free==null||disk.free<disk.budget?'warning':'')
  }
  if(low)element('p',t('Vérifiez l’espace disponible avant de continuer.'),$('details'),'warning')
  if($('sleepAfter').checked)element('p',t('Mettre en veille après la conversion')+' · 60 s',$('details'),'warning')
  if($('shutdown').checked)element('p',t('Éteindre après la conversion')+' · 60 s',$('details'),'warning')
  element('p',profileSummary(opts))
  if(!replacing)element('small',t('Dossier de sortie')+' · '+outputPath(output))
  if(opts.transform.crop)element('p',t('Le recadrage coupe les bords de l’image.'),$('details'),'warning')
  if(opts.transform.exact)element('p',t('Réserve au maximum 5 % pour atteindre la taille exacte. Sinon, aucune copie.'),$('details'),'warning')
  if(opts.target)element('p',t('Le débit cible remplace la qualité. Vérifiez le résultat sur un extrait.'))
  if(results.some(e=>e.risk))element('strong',t('Risque de perte de qualité'))
  const unsafe=results.filter(riskItem)
  if(unsafe.length){
    const remove=element('button',t('Exclure les vidéos à risque')+' · '+unsafe.length)
    remove.id='excludeRisk'
    remove.onclick=()=>{
      for(const row of unsafe)rows.get(row.id).box.checked=false
      $('panel').close()
      filterLibrary()
      status(t('Exclu')+' · '+unsafe.length)
    }
  }
  const list=element('div','',$('details'),'impactList')
  const ordered=[...results.entries()].sort(([,a],[,b])=>Number(riskItem(b))-Number(riskItem(a)))
  for(const [index,entry] of ordered){
    const v=rows.get(entry.id).video
    const row=element('div','',list,'impactRow')
    if(!entry.error&&opts.codec!=='copy'){
      const preview=element('button',t('Comparer'),row,'preview')
      preview.onclick=()=>inspectFrame(v)
    }
    element('strong',v.name,row)
    if(replacing){
      element('small','→ '+targets[index],row)
      if(!permanentMode())element('small',t('Sauvegardes')+' · '+backupPath(backupBase||targets[index].replace(/[^\\/]+$/,'')),row)
    }
    const limit=opts.target?opts.target*(opts.transform.decimal?1000000:1048576):0
    const reduction=limit&&limit<v.size?' · ≥ '+(100*(1-limit/v.size)).toFixed(1)+' % '+t('de réduction'):''
    element('small',bytes(v.size)+reduction+'   ·   '+dimensionsText(v)+' → '+dimensionsText(entry)+(entry.bps?'   ·   ≈ '+Math.round(entry.bps/1000)+' kb/s':''),row)
    if(entry.error)element('span',t(entry.error),row,'error')
    else if(entry.risk)element('span',t('Débit faible. Réduis la résolution ou augmente la taille.'),row,'warning')
    renderAudit(entry.audit,row)
  }
  const actions=element('div','',$('details'),'actions')
  const go=element('button',t(replacing?'Convertir et remplacer':opts.codec==='copy'?'Remux':'Compresser'),actions,replacing?'accent replaceAction':'accent')
  if(replacing&&permanentMode()){
    go.textContent=t('Remplacer définitivement')
    go.className='danger'
    const cancel=element('button',t('Annuler'),actions)
    cancel.onclick=()=>$('panel').close()
    cancel.focus()
  }
  go.id='confirmBatch'
  go.disabled=results.some(r=>r.error||r.audit?.blocked)||space.some(x=>x.free!=null&&(x.free<1048576||opts.transform.exact&&x.free<x.budget))
  go.onclick=()=>{$('panel').close();if(decision!==$('replaceOriginals').value)return;return start(false,null,replacing,space)}
}
async function inspectFrame(video,entries=[],choice=null,at=null){
  if(busy||!settingsValid())return
  const key=choice??$('preset').value
  const opts=choice===null?options():profileForStudio(choice)
  if(opts.codec==='copy')return status(t('Remux · image identique'))
  const name=key?Array.from($('preset').options).find(o=>o.value===key).textContent:t('Réglages manuels')
  if($('panel').open)$('panel').close()
  if(!entries.length&&choice===null&&studio.current?.video===video&&studio.pair?.point===at&&studio.signature===JSON.stringify(opts)){
    comparisonPanel(video,[{name,key,opts,data:studio.pair,customPoint:true}],'')
    return
  }
  lock(true)
  progress.removeAttribute('value')
  status(t('Comparaison temporaire · ')+video.name+' · '+name)
  let error=''
  try{
    const data=await invoke('preview',{id:video.id,options:opts,at:at??entries[0]?.data.point??null})
    if(!entries.length&&studio.current?.video===video&&data.point===studio.point&&choice===null){
      studio.pair=data
      rememberEstimate(video,data.analysis)
    }
    entries.push({name,key,opts,data,customPoint:at!=null})
    status(t('Aperçu terminé · Aucune copie enregistrée'))
  }catch(e){error=t(String(e));status(error)}
  finally{lock(false)}
  if(entries.length)comparisonPanel(video,entries,error)
  else if(error)studioNotice(error)
}
function comparisonPanel(video,entries,error){
  panel(video.name)
  const area=element('div','',$('details'),'compare')
  const left=element('img','',element('div','',area,'layer'))
  const right=element('img','',element('div','',area,'layer'))
  const slider=element('input','')
  slider.type='range';slider.id='divider';slider.value=50
  slider.setAttribute('aria-label',t('Comparaison des profils'))
  slider.oninput=()=>area.style.setProperty('--pos',slider.value+'%')
  slider.oninput()
  const selectors=element('div','',$('details'),'pair')
  const choices=[{name:t('Originale'),image:entries[0].data.before},...entries.map(e=>({name:e.name,image:e.data.after}))]
  for(const [side,img,index] of [['A',left,entries.length-1],['B',right,entries.length]]){
    const sel=element('select','',selectors)
    sel.id='side'+side
    sel.setAttribute('aria-label',side)
    choices.forEach((v,i)=>sel.add(new Option(side+' · '+v.name,i)))
    sel.value=index
    sel.onchange=()=>{img.src=choices[+sel.value].image;img.alt=choices[+sel.value].name}
    sel.onchange()
  }
  playback(video,entries,area,selectors)
  const best=entries.filter(e=>e.data.analysis?.accepted&&e.data.analysis.metric!=="VMAF"&&e.data.analysis.score>=.95&&e.data.analysis.estimated<video.size).sort((a,b)=>a.data.analysis.estimated-b.data.analysis.estimated)[0]
  if(entries.length>1&&best)element('small',t('Plus petite estimation avec SSIM ≥ 0,95')+' · '+best.name)
  const cards=element('div','',$('details'),'results')
  for(const [i,{name,key,opts,data}] of entries.entries()){
    const item=element('div','',cards,'sampleCard')
    element('strong',name,item)
    element('small',dimensionsText(data),item)
    element('small',data.mode.toUpperCase()+' · '+opts.codec.toUpperCase()+t(' · SSIM moyen ')+data.ssim.toFixed(3),item)
    if(data.analysis){
      const plan=data.analysis
      const gain=Math.round((1-plan.estimated/video.size)*100)
      if(plan.metric==='VMAF')for(const trial of plan.trials||[]){
        element('small','Q'+trial.quality+' · VMAF '+trial.score.toFixed(2)+' · ≈ '+bytes(trial.estimated),item)
      }
      element('b','≈ '+(opts.target&&opts.transform?.decimal?(plan.estimated/1000000).toFixed(1)+' '+t('Mo'):bytes(plan.estimated))+' ('+(gain>0?'−':'+')+Math.abs(gain)+' %)',item)
      element('small',t(plan.state)+' · '+quantity(plan.segments,' extrait(s)')+' · '+(plan.metric==='VMAF'?'VMAF ':'SSIM min. ')+plan.score.toFixed(3),item,plan.accepted===false?'warning':'')
    }
    const use=element('button',t('Utiliser ce profil'),item,'useProfile')
    use.disabled=!!watchMode
    use.dataset.index=i
    use.onclick=()=>{
      clearEstimates()
      applySettings(opts)
      $('preset').value=key
      $('panel').close()
      $('videoTab').click()
      if(studio.current?.video===video&&Number.isFinite(data.point)){
        studio.revision++
        studio.point=data.point
        studio.pair=data
        rememberEstimate(video,data.analysis)
        showEncoded()
      }
      refresh()
      status(t('Profil appliqué')+' · '+name)
    }
  }
  if(error)element('p',error,$('details'),'error')
  if(entries.length<4){
    const actions=element('div','',$('details'),'addSample')
    const select=element('select','',actions)
    select.id='sampleProfile'
    select.setAttribute('aria-label',t('Profil'))
    for(const opt of $('preset').options){
      if(opt.value&&!opt.disabled&&presetOptions(opt.value).codec!=='copy'&&!entries.some(e=>e.key===opt.value))select.add(new Option(opt.textContent,opt.value))
    }
    const add=element('button',t('Comparer avec'),actions,'accent')
    $('details').prepend(actions)
    add.id='addProfile'
    add.onclick=()=>inspectFrame(video,entries,select.value)
  }
  element('small',t('Même instant, taille estimée. Le SSIM mesure chaque extrait à sa résolution de sortie.'))
  $('panel').scrollTop=0
}
function playback(video,entries,area,selectors){
  const toolbar=element('div','',$('details'),'playback')
  const position=element('select','',toolbar)
  position.id='clipPosition'
  position.setAttribute('aria-label',t('Passage'))
  for(const [text,n] of [['Début',0],['Milieu',50],['Fin',100]])position.add(new Option(t(text),n))
  position.value=50
  if(entries[0].customPoint){
    const point=entries[0].data.point
    position.add(new Option(t('Passage')+' · '+duration(point),'sample'))
    position.value='sample'
  }
  const length=element('select','',toolbar)
  length.id='clipLength'
  length.setAttribute('aria-label',t('Durée'))
  for(const n of [5,10,20])length.add(new Option(n+' s',n))
  const prepare=element('button',t('Lire un extrait'),toolbar)
  prepare.id='prepareClip'
  const zoom=element('select','',toolbar)
  zoom.setAttribute('aria-label','Zoom')
  zoom.id='zoom'
  for(const n of [1,2,4])zoom.add(new Option('× '+n,n))
  zoom.onchange=()=>area.style.setProperty('--zoom',zoom.value)
  area.onpointermove=e=>{
    const rect=area.getBoundingClientRect()
    area.style.setProperty('--anchor',((e.clientX-rect.left)/rect.width*100)+'% '+((e.clientY-rect.top)/rect.height*100)+'%')
  }
  const controls=element('div','',$('details'),'playback')
  controls.hidden=true
  const play=element('button',t('Lecture'),controls)
  play.id='playClips'
  const seek=element('input','',controls)
  seek.type='range';seek.min=0;seek.max=1000;seek.value=0;seek.id='seekClip'
  seek.setAttribute('aria-label',t('Passage'))
  const clock=element('span','',controls)
  const info=element('small','')
  let players=[],token=0,running=false
  const pause=()=>{
    running=false
    for(const player of players)player.pause()
    play.textContent=t('Lecture')
  }
  const reset=()=>{
    token++
    pause()
    for(const player of players){
      player.onended=player.onerror=null
      player.removeAttribute('src');player.load();player.remove()
    }
    players=[]
    controls.hidden=true;info.textContent=''
    area.querySelectorAll('img').forEach(image=>image.hidden=false)
  }
  $('panel').addEventListener('close',()=>{if(!area.isConnected||!$('panel').open)reset()},{once:true})
  selectors.addEventListener('change',reset)
  position.onchange=length.onchange=reset
  const span=()=>Math.min(...players.map(p=>p.duration||0))
  const sync=()=>{
    if(!running||!players.length)return
    if(!area.isConnected||!$('panel').open)return reset()
    const [a,b]=players
    if(!b.seeking&&Math.abs(a.currentTime-b.currentTime)>.085)b.currentTime=a.currentTime
    clock.textContent=a.currentTime.toFixed(1)+' / '+span().toFixed(1)+' s'
    seek.value=span()?1000*a.currentTime/span():0
    if(a.currentTime>=span()&&span())return pause()
    requestAnimationFrame(sync)
  }
  play.onclick=async()=>{
    if(running)return pause()
    if(players.some(p=>p.ended||p.currentTime>=span()-.04))players.forEach(p=>p.currentTime=0)
    running=true;play.textContent=t('Pause')
    try{await Promise.all(players.map(p=>p.play()));sync()}
    catch{if(running){pause();info.textContent=t('Lecture indisponible')}}
  }
  seek.oninput=()=>{
    pause()
    const time=span()*seek.value/1000
    players.forEach(p=>p.currentTime=time)
    clock.textContent=time.toFixed(1)+' / '+span().toFixed(1)+' s'
  }
  prepare.onclick=async()=>{
    if(busy){token++;await invoke('cancel');return}
    reset()
    const generation=token
    const seconds=+length.value
    const percent=position.value==='sample'?Math.min(100,Math.round(100*entries[0].data.point/Math.max(.01,video.seconds-seconds))):+position.value
    const config={id:video.id,seconds,position:percent}
    const ids=[$('sideA'),$('sideB')].map(e=>Number(e.value))
    const panel=$('panel')
    const disable=[...panel.querySelectorAll('button,select,input')].filter(el=>el!==prepare&&!el.disabled)
    const abort=e=>{e.preventDefault();prepare.click()}
    panel.addEventListener('cancel',abort)
    disable.forEach(el=>el.disabled=true)
    lock(true)
    prepare.textContent=t('Arrêter')
    info.textContent=t('Préparation…')
    const results=[]
    try{
      for(const id of ids){
        const result=results.length&&id===ids[0]?results[0]:await invoke('clip',{...config,options:entries[id-1]?.opts||null})
        if(generation!==token||!panel.open)throw Error(t('Arrêté'))
        results.push(result)
      }
      const layers=area.querySelectorAll('.layer')
      for(const [i,result] of results.entries()){
        const player=element('video','',layers[i])
        player.muted=true;player.playsInline=true;player.preload='auto'
        player.onended=pause
        player.onerror=()=>{reset();info.textContent=t('Lecture indisponible')}
        player.src=result.src
        players.push(player)
        layers[i].querySelector('img').hidden=true
      }
      seek.value=0
      controls.hidden=false
      info.textContent=[t('Aperçu muet · 720p maximum'),...results.map((r,i)=>r.bytes?
        (i?'B':'A')+' · '+bytes(r.bytes)+' · '+(r.ms/1000).toFixed(2)+' s'+(r.vmaf!=null?' · VMAF '+r.vmaf.toFixed(1):''):'')].filter(Boolean).join('   /   ')
    }catch(error){info.textContent=t(String(error))}
    finally{
      lock(false)
      panel.removeEventListener('cancel',abort)
      disable.forEach(el=>el.disabled=false)
      prepare.textContent=t('Lire un extrait')
    }
    if(players.length===2)await play.onclick()
  }
}

