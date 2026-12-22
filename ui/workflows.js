function cleanedPath(value){
  const text=value.trim()
  return text.length>=2&&text.startsWith('"')&&text.endsWith('"')?text.slice(1,-1):text
}
function openPath(value=''){
  if(busy||watchMode||$('panel').open)return
  showAdd(false)
  if(!$('preferences').hidden)$('appMenu').click()
  panel(t('Fichier ou dossier'))
  const row=element('div','',$('details'),'directSource')
  const field=element('input','',row)
  field.id='directPath'
  field.dir='ltr'
  field.spellcheck=false
  field.placeholder=t('Saisir un chemin')
  field.setAttribute('aria-label',t('Fichier ou dossier'))
  field.value=cleanedPath(value)
  const submit=element('button',t('Analyser'),row,'accent')
  submit.onclick=()=>{
    const source=cleanedPath(field.value)
    if(!source){field.focus();return}
    $('panel').close()
    acceptSources([source],false)
  }
  field.onkeydown=e=>{if(e.key==='Enter'&&!e.isComposing){e.preventDefault();submit.click()}}
  field.focus()
}
function setupPaths(){
  $('typePath').onclick=()=>openPath()
  $('changeMedia').onclick=()=>openPath()
  document.addEventListener('keydown',e=>{
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='l'&&!$('panel').open){
      e.preventDefault()
      openPath()
    }
  })
  document.addEventListener('paste',e=>{
    if(!inStudio()||$('welcome').hidden||!$('preferences').hidden||$('panel').open||
      busy||watchMode||e.target.closest('input,textarea,select,[contenteditable]'))return
    const text=cleanedPath(e.clipboardData?.getData('text/plain')||'')
    if(/^(?:[a-z]:[\\/]|\\\\|\/)/i.test(text)&&!/\r|\n/.test(text)){
      e.preventDefault()
      openPath(text)
    }
  })
}

// The studio stores personal presets locally. Shared files are read through Rust,
// and are never silently substituted for the settings in an open batch.
let sharedCatalog={profiles:[],errors:[]},catalogRequest=0
function profilePayload(name){
  return JSON.stringify({type:'FrameTuck/1',name,options:options()},null,2)
}
function updateSharedMenu(){
  const select=$('preset')
  const existing=select.value
  select.querySelector('optgroup')?.remove()
  if(sharedCatalog.profiles.length){
    const group=document.createElement('optgroup')
    group.label=t('Dossier de profils')
    for(const p of sharedCatalog.profiles)group.append(new Option(p.name,'shared:'+p.name))
    select.append(group)
  }
  if(existing.startsWith('shared:'))select.value=''
  else select.value=existing
}
async function loadShared(action='list',raw=null){
  const revision=++catalogRequest
  const result=await invoke('shared_profiles',{action,raw})
  if(revision!==catalogRequest||!result)return
  sharedCatalog=result
  updateSharedMenu()
}
function sharedControls(){
  const area=element('section','',$('details'),'profileFolder')
  const {directory,profiles:available,errors,fixed}=sharedCatalog
  const line=element('div','',area,'split')
  element('strong',t('Dossier de profils'),line)
  const add=(id,label,action)=>{
    const button=element('button',t(label),line)
    button.id=id
    button.onclick=async()=>{
      const field=$('profileName')
      const name=field.value.trim()
      if(action==='save'&&!name){field.setCustomValidity(t("Nom du profil"));field.focus();field.reportValidity();return}
      const buttons=[...line.querySelectorAll('button')]
      buttons.forEach(b=>b.disabled=true)
      try{
        await loadShared(action,action==='save'?profilePayload(name):null)
        if(!area.isConnected)return
        area.remove()
        sharedControls()
        if(action==='save'){
          field.value=''
          $('preset').value='shared:'+name
          element('p',t('Profil enregistré')+' · '+name)
        }
      }catch(e){if(area.isConnected)element('p',t(String(e)),area,'error')}
      finally{buttons.forEach(b=>b.disabled=false)}
    }
  }
  if(!fixed)add('chooseProfiles','Choisir un dossier','choose')
  if(directory){
    add('reloadProfiles','Actualiser','list')
    if(!fixed)add('detachProfiles','Dissocier','detach')
    element('small',directory,area)
    add('writeProfile','Enregistrer dans le dossier','save')
    for(const p of available){
      const row=element('div','',area,'split')
      const text=element('div','',row)
      element('b',p.name,text)
      element('small',profileSummary(p.options),text)
      element('button',t('Utiliser'),row).onclick=()=>{
        $('preset').value='shared:'+p.name
        $('preset').onchange()
        $('panel').close()
      }
    }
  }
  for(const message of errors)element('p',message,area,'error')
}
async function showCommand(){
  if(!selected().length || busy || watchMode || scanned!==$('path').value)return
  const ids=selected().map(r=>r.video.id)
  const raw=profilePayload('CLI')
  const windows=/Win/.test(navigator.platform)
  panel(t('Commande CLI')+' · '+(windows?'PowerShell':'Shell'))
  const hint=element('p',t('Originaux conservés')+' · '+t('Profil figé pour cette sélection.'))
  element('small',profileSummary(options()))
  try{
    const code=await invoke('cli_command',{ids,raw,output})
    if(!hint.isConnected||!$('panel').open)return
    const box=element('textarea','')
    box.id='commandText';box.readOnly=true;box.dir='ltr';box.rows=5
    box.setAttribute('aria-label',t('Commande CLI'))
    box.value=code
    const copy=element('button',t('Copier la commande'),$('details'),'accent')
    copy.id='copyCommand'
    copy.onclick=async()=>{
      box.focus();box.select()
      try{await navigator.clipboard.writeText(code);copy.textContent=t('Copié')}
      catch{copy.textContent=windows?'Ctrl + C':'Ctrl / ⌘ + C'}
    }
  }catch(e){if(hint.isConnected)element('p',t(String(e)),$('details'),'error')}
}
async function setupGuide(){
  if(!engineInfo)await engineReady
  if(!engineInfo)return toolsPanel()
  panel(t('Premiers pas'))
  const area=element('div','',$('details'),'firstGuide')
  const steps=[
    ['Choisir une vidéo','Commencez par une vidéo pour tester vos réglages.'],
    ['Estimer','Estimez la taille des copies avant la conversion.'],
    ['Comparer','Comparez un extrait à l’original, puis lancez la compression.']
  ]
  for(const [index,[name,detail]] of steps.entries()){
    const step=element('div','',area,'guideStep')
    element('span',String(index+1),step)
    const text=element('div','',step)
    element('b',t(name),text)
    element('small',t(detail),text)
  }
  const row=element('div','',area,'engineActions')
  const test=element('button',t('Tester le matériel'),row,'link')
  test.id='setupHardware'
  test.disabled=options().codec==='copy'
  test.onclick=()=>{$('panel').close();inspectHardware()}
  const done=element('button',t('Terminé'),row,scanned?'accent':'link')
  done.id='setupDone'
  const dismissGuide=()=>{
    try{localStorage.setItem('frametuck.guide','1')}catch{}
    $('firstRun').hidden=true
  }
  done.onclick=()=>{dismissGuide();$('panel').close()}
  if(!scanned&&!busy&&!watchMode){
    for(const [id,key,file] of [['setupFile','Choisir une vidéo',true],['setupFolder','Choisir un dossier',false]]){
      const button=element('button',t(key),row,file?'':'accent')
      button.id=id
      button.onclick=async()=>{
        $('panel').close()
        await pick(file)
        if(scanned)dismissGuide()
        else if(!$('panel').open&&!busy)await setupGuide()
      }
    }
  }
}
function setupWorkflows(){
  try{$('firstRun').hidden=localStorage.getItem('frametuck.guide')==='1'}catch{}
  $('firstRun').onclick=setupGuide
  loadShared().catch(e=>{sharedCatalog.errors=[String(e)]})
}
