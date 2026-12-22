// Translate labels only. Filenames, paths and custom preset names remain untouched.
// Follow the system until the user explicitly chooses a supported language.
function supportedLocale(tags){
  for(const tag of tags){
    const base=String(tag||'').trim().toLowerCase().split(/[-_]/)[0]
    if(base==='fr'||languages.includes(base))return base
  }
  return 'en'
}
const browserLanguage=()=>supportedLocale([navigator.language,...(navigator.languages||[])])
let nativeLanguage='',languageChoice='system'
try{
  const saved=localStorage.getItem('squeeze.lang')
  if(saved==='fr'||languages.includes(saved))languageChoice=saved
}catch{}
function currentLanguage(){
  if(languageChoice!=='system')return languageChoice
  return nativeLanguage?supportedLocale([nativeLanguage]):browserLanguage()
}
let locale=currentLanguage()
function t(key){
  if(locale==='fr'||!Object.hasOwn(messages,key))return key
  return messages[key][languages.indexOf(locale)]??messages[key][0]
}
const staticLabels=[]
const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT)
while(walker.nextNode()){
  const node=walker.currentNode
  const key=node.data.trim()
  if(Object.hasOwn(messages,key)){
    const original=node.data
    staticLabels.push(()=>{if(node.isConnected)node.data=original.replace(key,t(key))})
  }
}
for(const el of document.querySelectorAll('[title],[placeholder],[aria-label]')){
  for(const name of ['title','placeholder','aria-label']){
    const key=el.getAttribute(name)
    if(key)staticLabels.push(()=>el.setAttribute(name,t(key)))
  }
}
function renderLanguage(){
  document.documentElement.lang=locale
  document.documentElement.dir=['ar','ur'].includes(locale)?'rtl':'ltr'
  document.getElementById('lang').value=languageChoice
  for(const render of staticLabels)render()
}
renderLanguage()
function setupLanguage(){
  $('lang').onchange=()=>{
    languageChoice=$('lang').value
    try{localStorage.setItem('squeeze.lang',languageChoice)}catch{}
    applyLanguage()
  }
  function applyLanguage(){
    locale=currentLanguage()
    renderLanguage()
    const group=$('preset').querySelector('optgroup')
    if(group)group.label=t('Dossier de profils')
    renderHealth()
    updateHistory()
    watchLabel()
    setOutput(output)
    syncSettings()
    if(watchMode)lockWatch()
    for(const {video,state,row} of catalog){
      if(video.error){
        state.textContent=t('Exclu')
        row.querySelector('.sub').textContent=t(video.error)
      }else{
        if(state.render)state.render()
        else state.textContent=t(video.recommended?'Conseillé':'Sur demande')
        row.querySelector('.preview').textContent=t('Comparer')
        const view=row.querySelector('.viewClip')
        view.title=t('Ouvrir dans Conversion')+' · '+video.name
        view.setAttribute('aria-label',view.title)
        if(video.changedTo)row.querySelector('.sub').textContent=t('Réanalyse nécessaire')
        else updateMetadata(row,video)
      }
    }
    if(catalog.length)filterLibrary()
    else {
      $('total').textContent='0'+t(' fichiers')
      $('emptyTitle').textContent=t(scanned?'Aucune vidéo trouvée':'Déposez vos vidéos ici')
      $('emptyText').textContent=t(scanned?'Vérifiez le chemin ou choisissez un autre dossier.':'Ajoutez des fichiers ou des dossiers. Les originaux sont conservés par défaut.')
    }
    status(t(scanned?(scanComplete?'Analyse terminée':'Analyse interrompue'):'Prêt pour l’analyse'))
    refresh()
  }
  window.addEventListener('languagechange',()=>{if(languageChoice==='system'&&!nativeLanguage)applyLanguage()})
  return invoke('ui_language').then(tag=>{
    if(typeof tag==='string'&&tag)nativeLanguage=tag
    if(currentLanguage()!==locale)applyLanguage()
  }).catch(()=>{})
}

const singularLabels={
 ' fichier(s)':' fichier',' extrait(s)':' extrait',' erreur(s)':' erreur',
 ' copie(s) · ':' copie · ',' lot(s) à reprendre':' lot à reprendre',
 'nouveau(x) fichier(s)':'nouveau fichier'
}
function quantity(n,key){
 const suffix=t(n===1&&Object.hasOwn(singularLabels,key)?singularLabels[key]:key)
 const label=locale==='fr'?suffix.replaceAll('(s)',n>1?'s':'').replaceAll('(x)',n>1?'x':''):suffix
 return new Intl.NumberFormat(locale).format(n)+(key==='nouveau(x) fichier(s)'?' ':'')+label
}
