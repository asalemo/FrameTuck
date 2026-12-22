// The studio and the detailed queue share one catalog, one settings panel
// and one conversion path. Previewing a clip never changes the batch selection.
const studio={
  ready:false,current:null,signature:'',point:0,encoded:false,revision:0,
  pair:null,fetching:false,queued:false,offset:0,toast:null,note:null,observer:null
}
const inStudio=()=>document.body.classList.contains('studio')
const studioTime=seconds=>duration(seconds).replace(/^00:/,'')
function studioSize(n){
  const size=Math.abs(n)
  const [unit,scale]=size>=1e9?[t('Go'),1e9]:size>=1e6||!size?[t('Mo'),1e6]:size>=1000?[locale==='fr'?'ko':'kB',1000]:[locale==='fr'?'o':'B',1]
  return new Intl.NumberFormat(locale,{maximumFractionDigits:size>=1e9?1:2}).format(n/scale)+' '+unit
}
function studioNotice(message){
  if(!studio.ready||!inStudio()||(busy&&!$('stop').hidden))return
  const toast=$('studioToast')
  clearTimeout(studio.toast)
  toast.textContent=message
  toast.hidden=!message
  studio.toast=setTimeout(()=>{toast.hidden=true},4300)
}
function screenHint(message,ms=0){
  clearTimeout(studio.note)
  $('screenNote').textContent=message
  $('screenNote').hidden=!message
  if(ms)studio.note=setTimeout(()=>screenHint(''),ms)
}
function setStudio(show,entry=null){
  if(busy)return
  showAdd(false)
  $('studioToast').hidden=true
  $('screenVideo').pause()
  document.body.classList.toggle('studio',show)
  try{sessionStorage.setItem('frametuck.viewer',show?'studio':'list')}catch{}
  studio.requested=entry
  refresh()
  if(show){
    studio.current?.film?.scrollIntoView({block:'nearest',inline:'nearest'})
    if(entry)entry.film.querySelector('button').focus({preventScroll:true})
  }else{
    studio.current?.row.scrollIntoView({block:'nearest'})
  }
}
function openClip(video){
  const entry=visibleRows().find(r=>r.video===video)
  if(entry)setStudio(true,entry)
}
function clearBatchResult(){
  $('batchResult').hidden=true
}
function showBatchResult(copies,replace,permanent){
  $('resultText').textContent=$('status').textContent
  $('resultOpen').hidden=!copies||permanent
  $('resultOpen').textContent=t(replace?'Sauvegardes':'Voir les copies')
  $('resultOpen').onclick=replace?()=>backupManager():openCopies
  $('batchResult').hidden=false
}
function sizeChange(saved){
  return t(saved<0?'Augmentation de taille':'Réduction de taille')+' '+studioSize(Math.abs(saved))
}
function batchSummary(copies,skipped,failures,saved,stopped,replace=false,permanent=false){
  const counted=(n,one,many)=>n?t(n===1?one:many).replace('{n}',n):''
  return [
    stopped?t('Arrêté'):'',
    replace?counted(copies,'1 vidéo remplacée','{n} vidéos remplacées'):counted(copies,'1 copie créée','{n} copies créées'),
    counted(skipped,'1 vidéo ignorée','{n} vidéos ignorées'),
    counted(failures,'1 erreur','{n} erreurs'),
    copies&&saved?sizeChange(saved):'',
    copies&&replace&&!permanent?t('Sauvegardes dans l’historique'):''
  ].filter(Boolean).join(' · ')||t('Conversion terminée')
}
function showAdd(show){
  $('addOptions').hidden=!show
  $('addMedia').setAttribute('aria-expanded',String(show))
  if(show)$('addRecursive').checked=$('recursive').checked
}
function showSettings(show=true){
  if(!inStudio()||busy)return
  document.body.classList.toggle('docked',show)
  $('settingsToggle').setAttribute('aria-expanded',String(show))
  if(show)$('hideInspector').focus({preventScroll:true})
  else $('settingsToggle').focus({preventScroll:true})
}
function studioSettings(){
  if(!studio.ready)return
  const opts=options()
  const key=JSON.stringify(opts)
  if(studio.signature!==key){
    studio.signature=key
    studio.pair=null
    if(studio.encoded&&studio.current)showOriginal()
  }
  const copy=opts.codec==='copy'
  $('viewEncoded').disabled=$('studioCompare').disabled=busy||!studio.current||copy
  if(!inStudio())$('start').textContent=copy?'Remux':t('Compresser')
  $('spec').textContent=copy?'Remux · '+opts.format.toUpperCase():[opts.format.toUpperCase(),$('codec').selectedOptions[0]?.textContent,
    opts.engine==='amf'?'AMD AMF':opts.engine==='auto'?$('engine').selectedOptions[0]?.textContent:opts.engine.toUpperCase()].join('   ·   ')
  for(const button of $('quickProfiles').children){
    const active=button.dataset.profile===$('preset').value
    button.setAttribute('aria-pressed',String(active))
    button.disabled=busy||!!watchMode
  }
  const replace=replacingFiles()
  $('safety').querySelector('span').textContent=t(permanentMode()?'Remplacer définitivement':replace?'Remplacer avec sauvegarde':'Originaux conservés')
  $('safety').classList.toggle('replacing',replace)
  if(inStudio())studioSummary(selected())
}
function studioSummary(items){
  const n=items.length
  const sum=items.reduce((s,r)=>s+r.video.size,0)
  const complete=n&&items.every(r=>r.video.projection?.key===studio.signature)
  const saved=complete?items.reduce((s,r)=>s+r.video.projection.gain,0):0
  $('initialSize').textContent=n?studioSize(sum):t('Aucune sélection')
  $('newSize').textContent=complete?studioSize(sum-saved):''
  $('sizes').querySelector('i').hidden=$('newSize').hidden=!complete
  $('savingLabel').textContent=!complete?t('Estimer'):saved>0?
    t('Gain estimé de {n} %').replace('{n}',Math.round(100*saved/sum)):t('Aucun gain')
  $('readout').disabled=busy||(!n&&!catalog.length)||$('path').value!==scanned
  if(!n)$('savingLabel').textContent=catalog.length?t('Vidéos à convertir'):''
  $('readout').title=[$('initialSize').textContent,$('newSize').textContent,$('savingLabel').textContent].filter(Boolean).join(' · ')
  $('readout').closest('footer').classList.toggle('wideSizes',complete&&$('sizes').textContent.trim().length>13)
  $('safety').disabled=busy
  $('start').textContent=replacingFiles()?t(permanentMode()?'Remplacer définitivement':'Convertir et remplacer'):
    $('codec').value==='copy'?'Remux':t(n>1?'Compresser les {n} vidéos':n?'Compresser la vidéo':'Compresser').replace('{n}',n)
}
function syncStudio(items){
  if(!studio.ready)return
  const enabled=inStudio()
  const warning=$('dependencyWarning')
  if(enabled&&warning.parentNode!==$('viewport'))$('viewport').append(warning)
  if(!enabled&&warning.parentNode===$('viewport'))$('library').querySelector('.top').after(warning)
  document.body.classList.toggle('working',busy)
  if(busy){$('studioToast').hidden=true;$('screenVideo').pause();showAdd(false)}
  $('sourceFolder').disabled=$('studioTab').disabled=$('libraryToggle').disabled=busy
  $('studioTab').setAttribute('aria-pressed',String(enabled))
  $('libraryToggle').setAttribute('aria-pressed',String(!enabled))
  const outputHost=enabled?$('delivery'):document.querySelector('.sourceOptions')
  if($('outputControls').parentNode!==outputHost)outputHost.append($('outputControls'))
  $('outputControls').hidden=enabled&&replacingFiles()
  $('clipCount').textContent=items.length===catalog.length?String(catalog.length):items.length+' / '+catalog.length
  $('clipCount').hidden=!catalog.length
  $('libraryToggle').title=t('Vidéos à convertir')+' · '+items.length+' / '+catalog.length
  $('goQueue').disabled=busy||!!watchMode||!rows.size
  $('spec').title=$('spec').textContent
  $('addMedia').disabled=busy||!!watchMode
  $('welcomeRecursive').checked=$('addRecursive').checked=$('recursive').checked
  for(const [a,b] of [['studioCopies','open'],['studioWatch','watch'],['studioAssistant','advisor'],['studioEstimate','estimate']])$(a).disabled=$(b).disabled
  $('studioWatch').textContent=$('watch').textContent
  $('appMenu').classList.toggle('pending',inStudio()&&!!watchMode)
  $('studioHistory').classList.toggle('pending',$('history').classList.contains('pending'))
  $('screenCancel').disabled=$('stop').hidden||$('stop').disabled
  if(!enabled){
    if(studio.current&&(!catalog.includes(studio.current)||studio.current.video.changedTo))resetScreen()
    $('start').textContent=$('codec').value==='copy'?'Remux':t('Compresser')
    return
  }
  updateTransport()
  const videos=visibleRows()
  const folder=explicitPaths?.length?explicitPaths[0]:scanned
  const segments=(folder||'').split(/[\\/]/).filter(Boolean)
  const label=segments[segments.length-(filesMode?2:1)]
  $('sourceFolder').hidden=!label||explicitPaths?.length>1
  $('folderLabel').textContent=label||''
  $('sourceFolder').title=t('Vidéos à convertir')+' · '+(folder||'')
  $('welcomeTitle').textContent=t(!scanned?'Déposez vos vidéos ici':!count?'Aucune vidéo trouvée':'Aucune sélection')
  $('welcomeNote').textContent=t(!scanned?'Ajoutez des fichiers ou des dossiers. Les originaux sont conservés par défaut.':!count?'Vérifiez le chemin ou choisissez un autre dossier.':'Vidéos à convertir')
  $('welcomeList').hidden=!catalog.length
  $('welcome').hidden=!!videos.length||(busy&&!scanned&&!$('stop').hidden)
  $('screen').hidden=!videos.length
  $('filmstrip').hidden=!videos.length
  $('studio').classList.toggle('unloaded',!videos.length)
  $('studioCompare').disabled=busy||!videos.length
  studioSettings()
  if(busy)return
  fillFilms(videos)
  const requested=studio.requested
  studio.requested=null
  if(videos.includes(requested)||!videos.includes(studio.current)){
    const focus=videos.includes(requested)?requested:videos.find(r=>r.box.checked)||videos[0]
    if(focus)focusFilm(focus)
    else resetScreen()
  }
  $('viewEncoded').disabled=$('studioCompare').disabled=!studio.current||$('codec').value==='copy'
}
function fillFilms(entries){
  const strip=$('films')
  const same=entries.length===strip.childElementCount&&entries.every((entry,i)=>entry.film===strip.children[i])
  if(!same){
    studio.observer.disconnect()
    const fragment=document.createDocumentFragment()
    for(const entry of entries){
      const {video,box}=entry
      if(!entry.film){
        const film=element('div','',fragment,'film')
        const focus=element('button','',film,'filmFocus plain')
        const thumb=element('img','',focus)
        thumb.alt='';thumb.dataset.id=video.id
        const caption=element('span','',focus)
        element('b',video.name.split(/[\\/]/).pop(),caption)
        element('small',studioTime(video.seconds),caption)
        focus.title=video.name+' · '+videoCodecLabel(video)
        focus.onclick=()=>focusFilm(entry)
        const check=element('input','',film,'filmCheck')
        check.type='checkbox'
        check.setAttribute('aria-label',video.name)
        check.onchange=()=>{box.checked=check.checked;filterLibrary()}
        entry.film=film
      }
      fragment.append(entry.film)
      const image=entry.film.querySelector('img')
      if(!image.src)studio.observer.observe(image)
    }
    strip.replaceChildren(fragment)
  }
  for(const entry of entries){
    const check=entry.film.querySelector('input')
    check.checked=entry.box.checked
    entry.film.classList.toggle('omitted',!check.checked)
    entry.film.querySelector('button').setAttribute('aria-pressed',String(entry===studio.current))
  }
  requestAnimationFrame(stripArrows)
}
function stripArrows(){
  const strip=$('films')
  const pos=Math.abs(strip.scrollLeft)
  $('prevFilm').hidden=pos<2
  $('nextFilm').hidden=pos+strip.clientWidth>=strip.scrollWidth-2
}
function focusFilm(entry){
  if(!entry||busy||entry===studio.current)return
  resetScreen()
  studio.current=entry
  studio.point=entry.playhead??entry.video.seconds/2
  entry.row.setAttribute('aria-current','true')
  const focus=entry.film.querySelector('button')
  focus.setAttribute('aria-pressed','true')
  entry.film.scrollIntoView({block:'nearest',inline:'nearest'})
  $('poster').alt=entry.video.name
  $('poster').title=videoCodecLabel(entry.video)+(entry.video.hdr?' · '+t('Aperçu SDR'):'')
  showOriginal()
}
function resetScreen(){
  if(studio.current){
    studio.current.playhead=studio.point
    studio.current.row.removeAttribute('aria-current')
  }
  studio.encoded=false
  studio.current?.film?.querySelector('button').setAttribute('aria-pressed','false')
  studio.current=null
  studio.revision++
  studio.pair=null
  clearPlayer()
  $('poster').removeAttribute('src')
  screenHint('')
}
function updateClock(){
  const v=studio.current?.video
  if(!v)return
  $('timeRail').value=1000*studio.point/v.seconds
  $('railPlayed').style.width=($('timeRail').clientWidth*studio.point/v.seconds)+'px'
  $('timeLabel').textContent=studioTime(studio.point)+' / '+studioTime(v.seconds)
  $('timeRail').setAttribute('aria-valuetext',$('timeLabel').textContent)
}
function clearPlayer(){
  const player=$('screenVideo')
  player.pause()
  if(player.hasAttribute('src')){
    player.removeAttribute('src')
    player.load()
  }
  player.hidden=true
  $('poster').hidden=false
  updateTransport()
}
function updateTransport(){
  const paused=$('screenVideo').paused
  $('screenPlay').querySelector('i').className='glyph '+(paused?'play':'pauseGlyph')
  $('screenPlay').title=t(paused?'Lire un extrait':'Pause')
  $('screenPlay').setAttribute('aria-label',$('screenPlay').title)
}
function setSide(encoded){
  studio.encoded=encoded
  $('viewOriginal').setAttribute('aria-pressed',String(!encoded))
  $('viewEncoded').setAttribute('aria-pressed',String(encoded))
  updateClock()
}
function showOriginal(){
  if(!studio.current)return
  clearPlayer()
  setSide(false)
  screenHint('')
  studio.revision++
  if(studio.pair?.point===studio.point){
    $('poster').src=studio.pair.before
    return
  }
  $('poster').removeAttribute('src')
  loadPoster()
}
// Coalesce rapid scrubbing and film selection, and discard stale responses.
async function loadPoster(){
  if(studio.fetching){studio.queued=true;return}
  if(!studio.current||studio.encoded)return
  const {revision,point,current}=studio
  studio.fetching=true
  try{
    const src=await invoke('thumbnail',{id:current.video.id,at:point})
    if(!src)throw Error('thumbnail')
    if(revision===studio.revision){
      $('poster').src=src
    }
  }catch{
    if(revision===studio.revision)screenHint(t('Miniature indisponible'))
  }finally{
    studio.fetching=false
    if(studio.queued){studio.queued=false;loadPoster()}
  }
}
function rememberEstimate(video,result){
  if(!result?.estimate||!Number.isFinite(result.expectedSaving)){delete video.projection;return}
  video.projection={key:studio.signature,gain:result.expectedSaving}
}
async function screenJob(label,work){
  if(!studio.current||busy)return
  screenHint(t('Préparation…'))
  lock(true)
  progress.removeAttribute('value')
  status(t(label))
  try{await work();status(t('Aperçu terminé · Aucune copie enregistrée'))}
  catch(e){screenHint(t(String(e)),5000);status(t(String(e)))}
  finally{lock(false)}
}
async function showEncoded(){
  if($('codec').value==='copy')return screenHint(t('Remux · image identique'),3000)
  if(busy||!studio.current||!settingsValid())return
  clearPlayer()
  const {video}=studio.current
  const at=studio.point
  const display=()=>{
    $('poster').src=studio.pair.after
    setSide(true)
    screenHint('')
  }
  if(studio.pair?.point===at)return display()
  if(studio.encoded){
    studio.revision++
    $('poster').removeAttribute('src')
    setSide(false)
  }
  await screenJob('Aperçu',async()=>{
    const data=await invoke('preview',{id:video.id,options:options(),at})
    studio.revision++
    studio.pair=data
    rememberEstimate(video,data.analysis)
    display()
  })
  if(!studio.encoded&&!$('poster').hasAttribute('src'))loadPoster()
}
async function playScreen(){
  const player=$('screenVideo')
  if(!studio.current||busy)return
  if(!player.paused){player.pause();return}
  if(!player.hidden&&!player.ended){
    try{await player.play()}catch{screenHint(t('Lecture indisponible'),3000)}
    return
  }
  const video=studio.current.video
  const at=studio.point>=video.seconds-.08?0:studio.point
  await screenJob('Lecture',async()=>{
    const clip=await invoke('clip',{id:video.id,position:0,seconds:10,at,options:studio.encoded?options():null})
    studio.revision++
    studio.offset=Number(clip.offset)
    player.src=clip.src
    player.currentTime=Math.max(0,at-studio.offset)
    player.hidden=false
    $('poster').hidden=true
    screenHint((video.hdr?t('Aperçu SDR')+' · ':'')+t('Aperçu muet · 720p maximum'),2100)
    try{await player.play()}catch{clearPlayer();throw t('Lecture indisponible')}
  })
}
function setupStudio(){
  const player=$('screenVideo')
  const strip=$('films')
  studio.observer=new IntersectionObserver(events=>{
    for(const entry of events){
      const img=entry.target
      if(!entry.isIntersecting)continue
      studio.observer.unobserve(img)
      const row=rows.get(+img.dataset.id)?.row.querySelector('img')
      if(row?.src)img.src=row.src
      else pendingImages.add(img)
    }
    loadVisible()
  },{root:strip,rootMargin:'120px'})
  $('studioTab').onclick=()=>setStudio(true)
  $('sourceFolder').onclick=$('libraryToggle').onclick=$('resultList').onclick=()=>setStudio(false)
  $('resultOpen').onclick=openCopies
  $('dismissResult').onclick=clearBatchResult
  $('settingsToggle').onclick=()=>showSettings(!document.body.classList.contains('docked'))
  $('safety').onclick=()=>{
    showSettings()
    $('replaceOriginals').scrollIntoView({block:'nearest'})
    if(!$('replaceOriginals').disabled)$('replaceOriginals').focus()
  }
  $('hideInspector').onclick=()=>showSettings(false)
  $('target').addEventListener('invalid',()=>{
    if(inStudio()&&!document.body.classList.contains('docked'))showSettings()
    $('videoTab').click()
  })
  $('welcomeFolder').onclick=()=>pick(false)
  $('welcomeFile').onclick=()=>pick(true)
  $('welcomeList').onclick=()=>setStudio(false)
  $('welcomeRecursive').onchange=()=>{$('recursive').checked=$('welcomeRecursive').checked}
  $('addMedia').onclick=()=>showAdd($('addOptions').hidden)
  for(const [id,file] of [['addFile',true],['addFolder',false]]){
    $(id).onclick=async()=>{
      showAdd(false)
      const recursive=$('recursive').checked
      if(!file)$('recursive').checked=$('addRecursive').checked
      $('append').setAttribute('aria-pressed',String(!!scanned))
      try{await pick(file)}finally{
        if($('append').getAttribute('aria-pressed')==='true')$('recursive').checked=recursive
        $('append').setAttribute('aria-pressed','false')
      }
    }
  }
  setupPaths()
  document.addEventListener('pointerdown',e=>{
    if(!$('addOptions').hidden&&!e.target.closest('#addMedia,#addOptions'))showAdd(false)
  })
  document.addEventListener('keydown',e=>{
    if(e.key==='Escape'&&!$('panel').open){
      if(!$('addOptions').hidden){showAdd(false);$('addMedia').focus();return}
      if($('viewport').classList.contains('enlarged')){$('viewport').classList.remove('enlarged');return}
      if(!document.fullscreenElement&&$('preferences').hidden&&document.body.classList.contains('docked')&&!e.defaultPrevented)showSettings(false)
    }
    if(document.querySelector('dialog[open]')||busy||!inStudio()||!$('preferences').hidden||!$('addOptions').hidden)return
    if(e.code==='Space'&&e.target===document.body&&studio.current){e.preventDefault();playScreen()}
  })
  for(const [a,b] of [['studioCopies','open'],['studioWatch','watch'],['studioEstimate','estimate'],
    ['studioAssistant','advisor'],['studioHistory','history']]){
    $(a).onclick=()=>{$('appMenu').click();$(b).click()}
  }
  $('studioCompare').onclick=()=>{
    $('screenVideo').pause()
    if(studio.current)inspectFrame(studio.current.video,[],null,studio.point)
  }
  $('readout').onclick=()=>selected().length?start(true):setStudio(false)
  $('replaceOriginals').addEventListener('change',refresh)
  for(const button of $('quickProfiles').children){
    button.onclick=()=>{
      if(busy||watchMode)return
      $('preset').value=button.dataset.profile
      $('preset').onchange()
      refresh()
    }
  }
  $('viewOriginal').onclick=showOriginal
  $('viewEncoded').onclick=showEncoded
  $('screenPlay').onclick=playScreen
  player.onpause=player.onplay=updateTransport
  player.ontimeupdate=()=>{
    if(!player.hidden&&studio.current){
      studio.point=Math.min(lastPoint(),studio.offset+player.currentTime)
      updateClock()
    }
  }
  const lastPoint=()=>{
    const video=studio.current.video
    return Math.max(0,video.seconds-Math.min(video.seconds/2,1.1/(video.fps||24)))
  }
  $('timeRail').oninput=()=>{
    if(busy||!studio.current)return
    clearPlayer()
    studio.point=Math.min(lastPoint(),studio.current.video.seconds*Number($('timeRail').value)/1000)
    updateClock()
  }
  $('timeRail').onchange=()=>studio.encoded?showEncoded():showOriginal()
  $('fullScreen').onclick=async()=>{
    const view=$('viewport')
    if(document.fullscreenElement)return document.exitFullscreen()
    if(view.classList.contains('enlarged')){view.classList.remove('enlarged');return}
    try{await view.requestFullscreen()}catch{view.classList.add('enlarged')}
  }
  $('viewport').ondblclick=e=>{if(e.target.matches('img,video'))$('fullScreen').click()}
  $('screenCancel').onclick=()=>$('stop').click()
  strip.onscroll=stripArrows
  const scroll=n=>strip.scrollBy({left:n*strip.clientWidth*(document.documentElement.dir==='rtl'?-1:1),behavior:'smooth'})
  $('prevFilm').onclick=()=>scroll(-1)
  $('nextFilm').onclick=()=>scroll(1)
  strip.onwheel=e=>{
    if(Math.abs(e.deltaY)<=Math.abs(e.deltaX)||strip.scrollWidth<=strip.clientWidth)return
    e.preventDefault()
    strip.scrollLeft+=e.deltaY*(document.documentElement.dir==='rtl'?-1:1)
  }
  new ResizeObserver(stripArrows).observe(strip)
  new ResizeObserver(updateClock).observe($('timeRail'))
  studio.ready=true
  try{if(sessionStorage.getItem('frametuck.viewer')==='list')document.body.classList.remove('studio')}catch{}
  studioSettings()
}

