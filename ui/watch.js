// Monitoring is deliberately scoped to this window and its current folder.
let watchMode=null,watchTimer
function lockWatch(){
  for(const el of document.querySelectorAll('aside input,aside select,aside button:not(.tabs button,#hideInspector),#path,#scan,#browse,#pick,#pickFile,#browseFile,#destination,#resetOutput,#recursive'))el.disabled=true
  $('watch').disabled=busy
}
function watchLabel(){
  $('watchInfo').hidden=!watchMode
  $('watch').setAttribute('aria-pressed',String(!!watchMode))
  $('watch').textContent=t(watchMode?'Surveillance active':'Surveiller')
  if(watchMode){
    $('watchInfo').querySelector('span').textContent=t(watchMode.auto?'Conversion automatique des nouveautés conseillées':'Détection des nouveaux fichiers')+' · '+watchMode.count+' '+t('détectés')
  }
}
function disarmWatch(){
  clearInterval(watchTimer)
  watchMode=null
  watchLabel()
}
async function stopWatch(){
  disarmWatch()
  if(!busy){
    lock(true,false)
    try{await invoke('watch_folder',{action:'stop'});status(t('Surveillance désactivée.'))}
    catch(e){status(t(String(e)))}
    finally{lock(false)}
  }
}
async function pollWatch(){
  if(!watchMode||busy||$('panel').open||!$('preferences').hidden)return
  const current=watchMode
  let incoming=[]
  lock(true,false)
  const slow=setTimeout(()=>{
    lock(true)
    progress.removeAttribute('value')
  },1000)
  try{
    const files=await invoke('watch_folder',{action:'poll'})
    if(current!==watchMode||!files.length)return
    for(const video of files){
      add(video)
      if(!video.error){
        const item=rows.get(video.id)
        item.box.checked=false
        if(video.recommended)incoming.push(item)
      }
    }
    current.count+=files.length
    watchLabel()
    showLibrary()
    status(quantity(files.length,'nouveau(x) fichier(s)'))
  }catch(e){disarmWatch();status(t(String(e)));sendNotice(t('À vérifier')+' · '+t('Surveillance désactivée.'))}
  finally{clearTimeout(slow);lock(false)}
  if(current===watchMode&&current.auto&&incoming.length){
    resumeKey=null
    await start(false,incoming)
  }
}
function setupWatch(){
  $('endWatch').onclick=stopWatch
  $('watch').onclick=()=>{
    if(watchMode)return stopWatch()
    if(!settingsValid())return
    panel(t('Surveiller ce dossier'))
    const folder=scanned
    const opts=options()
    element('strong',folder)
    element('p',t('Pendant cette session, les nouveaux fichiers sont ajoutés après deux contrôles de stabilité. Les vidéos déjà présentes restent inchangées.'))
    element('small',profileSummary(opts))
    element('small',t('Dossier de sortie')+' · '+outputPath(output))
    if(opts.target)element('p',t('Le débit cible remplace la qualité. Vérifiez le résultat sur un extrait.'))
    if(opts.transform.crop)element('p',t('Le recadrage coupe les bords de l’image.'))
    const label=element('label','',$('details'),'watchChoice')
    const checkbox=element('input','',label)
    checkbox.type='checkbox'
    checkbox.id='autoWatch'
    element('span',t('Compresser automatiquement les nouvelles vidéos conseillées, même masquées par les filtres.'),label)
    element('p',t('Les réglages restent fixes jusqu’à la désactivation. Les originaux sont conservés.'))
    const enable=element('button',t('Activer la surveillance'),element('div','',$('details'),'actions'),'accent')
    enable.id='enableWatch'
    enable.onclick=async()=>{
      const auto=checkbox.checked
      $('panel').close()
      lock(true)
      progress.removeAttribute('value')
      try{
        await invoke('watch_folder',{action:'start'})
        $('shutdown').checked=false
        watchMode={auto,options:opts,count:0,folder}
        watchLabel()
        watchTimer=setInterval(pollWatch,15000)
        status(t('Surveillance active'))
      }catch(e){status(t(String(e)))}
      finally{lock(false)}
    }
  }
}
