const profilesKey='squeeze.profiles.v1'
const {builtIns,defaults:profileDefaults}=presetData
function presetOptions(key){
  const base=key.startsWith('shared:')?sharedCatalog.profiles.find(p=>p.name===key.slice(7)).options:
    Object.hasOwn(builtIns,key)?builtIns[key]:profiles[+key].options
  return {
    ...profileDefaults,...base,
    tracks:{...profileDefaults.tracks,...base.tracks},
    transform:{...profileDefaults.transform,...(Object.hasOwn(builtIns,key)?{hw_decode:true}:{}),decimal:!base.target,...base.transform}
  }
}
function sizeLabel(o){return (o.transform?.exact?'= ':'≤ ')+o.target+' '+(o.transform?.decimal?t('Mo'):t('Mio'))}
function profileForStudio(key){
  const opts=presetOptions(key)
  if(['archive','balanced','compact'].includes(key)){
    opts.engine=$('engine').value
    opts.transform.workers=+$('workers').value
    opts.transform.threads=+$('threads').value
  }
  return opts
}
const builtInCount=Object.keys(builtIns).length+1
let profiles=[]
try{
  const data=JSON.parse(localStorage.getItem(profilesKey)||'[]')
  if(Array.isArray(data))profiles=data.filter(p=>p&&p.options&&typeof p.name==='string')
}catch{storageWarning=t('Profils locaux illisibles.')}
function profileSummary(o){
  if(o.codec==='copy')return 'Remux · '+o.format.toUpperCase()+' · '+t('Copie sans perte')
  const trackLabel=(id,value)=>Array.from($(id).options).find(opt=>opt.value===String(value))?.textContent
  return [(o.codec||'hevc').toUpperCase(),o.format.toUpperCase(),o.engine.toUpperCase(),trackLabel('speed',o.speed||'standard'),t('Gain minimal')+' '+trackLabel('minGain',o.minGain??10),o.target?sizeLabel(o):'Q'+o.quality,o.transform?.extra||null,o.transform?.crop||null,o.transform?.fps?o.transform.fps+' fps':null,o.limit?o.limit+'p':t('Originale'),o.tracks&&o.tracks.audio!=='all'?t('Pistes audio')+' · '+trackLabel('audio',o.tracks.audio):null,o.tracks&&o.tracks.sound!=='copy'?trackLabel('sound',o.tracks.sound):null,o.tracks&&o.tracks.subtitles!=='all'?t('Sous-titres')+' · '+trackLabel('subtitles',o.tracks.subtitles):null,o.engine==='dual'&&o.transform?.gpu_policy?trackLabel('gpuPolicy',o.transform.gpu_policy||'fixed'):null,o.transform?.min_vmaf?(o.transform.vmaf_mode==='fast'?'VMAF ≈ ':'VMAF ≥ ')+o.transform.min_vmaf+' · '+trackLabel('vmafMode',o.transform.vmaf_mode||'balanced')+' · '+trackLabel('vmafDevice',o.transform.vmaf_device||'auto'):o.threshold?'SSIM ≥ '+(o.threshold/100).toFixed(2):null].filter(Boolean).join(' · ')
}
function expertValid(){
  const raw=$('extra').value.trim()
  if(!raw)return true
  const allowed={'-g':[1,1000]}
  if(['hevc','h264'].includes($('codec').value))Object.assign(allowed,{'-bf':[0,8],'-refs':[1,16]})
  const parts=raw.split(/ +/)
  for(let i=0;i<parts.length;i+=2){
    const key=parts[i],n=parts[i+1]
    if(!Object.hasOwn(allowed,key)||!/^\d+$/.test(n)||+n<allowed[key][0]||+n>allowed[key][1])return false
    delete allowed[key]
  }
  return true
}
function settingsValid(){
  if(!expertValid()){
    status(t('Options FFmpeg invalides'))
    return false
  }
  return $('target').reportValidity()
}
function syncFormats(){
  const format=$('format').value
  const allowed={webm:['av1','vp9','copy'],mp4:['hevc','h264','av1','copy'],mov:['hevc','h264','copy']}
  for(const opt of $('codec').options)opt.disabled=!!allowed[format]&&!allowed[format].includes(opt.value)
  if($('codec').selectedOptions[0]?.disabled)$('codec').value=format==='webm'?'av1':'h264'
  const copy=$('codec').value==='copy'
  for(const opt of $('sound').options){
    opt.disabled=format==='webm'?opt.value.startsWith('aac'):['mov','mp4'].includes(format)&&opt.value.startsWith('opus')
  }
  if($('sound').selectedOptions[0]?.disabled)$('sound').value=format==='webm'?'opus128':'aac192'
  if(copy){
    for(const [id,value] of Object.entries({engine:'auto',audio:'all',sound:'copy',subtitles:'all',limit:0,target:'',fps:0,crop:'',threshold:0,threads:0,extra:'',speed:'standard',minGain:-1}))$(id).value=value
  }
  for(const id of ['audio','subtitles','limit','target','unit','fps','crop','threads','extra','speed','minGain','diagnostics'])$(id).disabled=busy||copy
  $('extraError').hidden=expertValid()
  if($('extraError').hidden&&$('status').textContent===t('Options FFmpeg invalides'))status(t('Prêt pour l’analyse'))
  document.body.classList.toggle('remuxing',copy)
  $('extra').setAttribute('aria-invalid',String(!$('extraError').hidden))
  $('remuxHint').hidden=!copy
  $('expert').hidden=copy
  $('decodeOption').hidden=copy||$('codec').value==='vp9'||$('engine').value==='cpu'
  $('compareParallel').hidden=$('compareDecoders').hidden=/Mac/.test(navigator.platform)||copy||$('codec').value==='vp9'

  $('extraHint').textContent=['av1','vp9'].includes($('codec').value)?'-g 1–1000':'-g 1–1000 · -bf 0–8 · -refs 1–16'
  return copy
}
function syncSettings(){
  const copy=syncFormats()
  const vp9=$('codec').value==='vp9'
  $('keepWarning').hidden=copy||+$('minGain').value>=0
  const av1=$('codec').value==='av1'
  const mac=/Mac/.test(navigator.platform),linux=/Linux/.test(navigator.platform)
  for(const opt of $('engine').options){
    opt.disabled=opt.value==='v4l2m2m'?(!linux||$('codec').value!=='h264'):vp9?!['cpu','auto'].includes(opt.value):opt.value==='videotoolbox'?(!mac||av1):opt.value==='vaapi'?!linux:mac&&!['cpu','auto'].includes(opt.value)
    opt.hidden=opt.disabled
  }
  if($('engine').selectedOptions[0]?.disabled)$('engine').value='auto'
  $('engine').disabled=busy||copy
  $('workers').disabled=busy||$('engine').value==='v4l2m2m'
  if($('engine').value==='v4l2m2m')$('workers').value='1'
  const dual=$('engine').value==='dual'
  for(const item of $('workers').options){
    item.disabled=dual&&!['2','3'].includes(item.value)
    if(item.value==='3'||item.textContent.includes('NVENC')){
      item.value='3'
      item.textContent=dual?'3 · 2 NVENC + 1 AMF':'3'
    }
  }
  if(dual&&$('workers').value!=='3')$('workers').value='2'
  const triple=dual&&$('workers').value==='3'

  $('engine').querySelector('[value=cpu]').textContent=vp9?'CPU · libvpx VP9':av1?'CPU · libaom AV1':$('codec').value==='hevc'?'CPU · x265':'CPU · x264'
  $('sound').disabled=busy||copy||$('audio').value==='none'
  const capped=$('target').value!==''
  $('threshold').disabled=busy||copy||capped
  $('vmafNote').hidden=capped||copy||+$('threshold').value<180
  const metric=!$('vmafNote').hidden,constant=!capped&&!+$('threshold').value
  const policy=$('gpuPolicy')
  for(const item of policy.options){
    const allowed=item.value==='fixed'||(item.value==='pipeline'&&metric)||(!triple&&(['matched','predict'].includes(item.value)?constant:item.value==='smart'||metric))
    item.hidden=item.disabled=!allowed
  }
  if(policy.selectedOptions[0]?.disabled)policy.value='fixed'
  $('gpuPolicyRow').hidden=!dual||(!metric&&(!constant||triple))
  const matched=dual&&constant&&policy.value==='matched'
  $('matchNote').hidden=!matched
  const predicting=dual&&constant&&policy.value==='predict'
  $('predictNote').hidden=!predicting
  $('learnRow').hidden=!matched&&!predicting&&!metric
  $('adaptiveNote').hidden=capped||!+$('threshold').value||!$('vmafNote').hidden
  $('rateNotice').hidden=!capped
  $('exactOption').hidden=!capped||$('format').value!=='mp4'
  if($('exactOption').hidden)$('exact').checked=false
  $('exactHint').hidden=!$('exact').checked
  $('cropHint').hidden=!$('crop').value
  $('configSummary').textContent=profileSummary(options())
  $('qualities').disabled=busy||copy||capped
  $('qnum').textContent=$('quality').value
  studioSettings()
  scheduleSpace()
  for(const btn of document.querySelectorAll('[name=q]'))btn.checked=btn.value===$('quality').value
}
function applySettings(opts){
  for(const field of ['engine','limit','format','quality'])$(field).value=opts[field]
  $('speed').value=opts.speed||'standard'
  $('minGain').value=opts.minGain??10
  $('audio').value=opts.tracks?.audio||'all'
  $('sound').value=opts.tracks?.sound||'copy'
  $('subtitles').value=opts.tracks?.subtitles||'all'
  $('codec').value=opts.codec||'hevc'
  $('target').value=opts.target||''
  $('unit').value=!opts.target||opts.transform?.decimal?'MB':'MiB'
  $('workers').value=opts.transform?.workers||1
  $('threads').value=opts.transform?.threads||0
  $('fps').value=opts.transform?.fps||0
  $('crop').value=opts.transform?.crop||''
  $('hwDecode').checked=!!opts.transform?.hw_decode
  $('extra').value=opts.transform?.extra||''
  $('exact').checked=!!opts.transform?.exact
  $('gpuPolicy').value=opts.transform?.gpu_policy||'fixed'
  $('vmafMode').value=opts.transform?.vmaf_mode||'balanced'
  $('vmafDevice').value=opts.transform?.vmaf_device||'auto'
  $('learning').checked=!opts.transform?.no_learning
  $('threshold').value=opts.transform?.min_vmaf?100+opts.transform.min_vmaf:opts.threshold||0
  syncSettings()
}
function populateProfiles(){
  $('preset').querySelector('optgroup')?.remove()
  $('preset').length=builtInCount
  profiles.forEach((p,i)=>$('preset').add(new Option(p.name,String(i))))
  updateSharedMenu()
}
function storeProfiles(list){
  try{localStorage.setItem(profilesKey,JSON.stringify(list))}
  catch{element('p',t('Profil non enregistré. Stockage local indisponible.'));return false}
  profiles=list
  populateProfiles()
  return true
}
function manageProfiles(){
  if(!settingsValid())return
  panel(t('Profils personnalisés'))
  element('p',t('Réglages actuels · ')+profileSummary(options()))
  const line=element('div','',$('details'),'split')
  const field=element('input','',line)
  field.id='profileName';field.placeholder=t('Nom du nouveau profil');field.maxLength=55
  field.setAttribute('aria-label',t('Nom du profil'))
  const submit=element('button',t('Enregistrer'),line,'accent')
  submit.onclick=()=>{
    const name=field.value.trim()
    if(!name||profiles.some(p=>normalize(p.name)===normalize(name))){
      field.setCustomValidity(t('Choisissez un nom unique.'));field.reportValidity();return
    }
    if(storeProfiles([...profiles,{name,options:options()}])){
      $('preset').value=String(profiles.length-1)
      $('panel').close()
    }
  }
  field.oninput=()=>field.setCustomValidity('')
  field.onkeydown=e=>{
    if(e.key==='Enter'&&!e.isComposing){e.preventDefault();submit.click()}
  }
  profiles.forEach((p,i)=>{
    const row=element('div','',$('details'),'split')
    const area=element('div','',row)
    element('strong',p.name,area)
    element('small',profileSummary(p.options),area)
    const update=element('button',t('Mettre à jour'),row)
    update.onclick=()=>{
      if(update.textContent!==t('Confirmer')){update.textContent=t('Confirmer');return}
      if(storeProfiles(profiles.map((item,k)=>k===i?{...item,options:options()}:item))){
        $('preset').value=String(i)
        $('panel').close()
      }
    }
    const remove=element('button',t('Supprimer'),row)
    remove.onclick=()=>{
      if(remove.textContent===t('Supprimer')){remove.textContent=t('Confirmer');return}
      if(storeProfiles(profiles.filter((_,index)=>index!==i)))row.remove()
      $('panel').close()
    }
  })
  profileExchange()
  sharedControls()
  field.focus()
}
function clearEstimates(){
  let changed=false
  for(const {state,video} of rows.values()){
    if(!state.dataset.prediction)continue
    state.render=null
    delete state.dataset.prediction
    state.textContent=video.recommended?t('Conseillé'):t('Sur demande')
    changed=true
  }
  if(changed)status(t('Réglages modifiés. Relancez une estimation pour actualiser les résultats.'))
}
function setupProfiles(){
  for(const name of ['video','track','advanced']){
    $(name+'Tab').onclick=()=>{
      for(const other of ['video','track','advanced']){
        $(other+'Settings').hidden=other!==name
        $(other+'Tab').setAttribute('aria-pressed',String(other===name))
      }
    }
  }
  populateProfiles()
  $('manage').onclick=manageProfiles
  $('preset').onchange=()=>{
    clearEstimates()
    const key=$('preset').value
    if(key!=='')applySettings(profileForStudio(key))
    studioSettings()
    scheduleSpace()
  }
  document.querySelector('aside').addEventListener('input',e=>{
    if(e.target.closest('#automation')||e.target.id==='sleepAfter')return
    if(['preset','shutdown','replaceOriginals'].includes(e.target.id))return
    clearEstimates()
    if(e.target.id==='format'&&e.target.value==='webm'&&$('codec').value!=='copy')$('sound').value='opus128'
    if(e.target.id==='codec'&&e.target.value!=='copy'&&!$('remuxHint').hidden){
      $('minGain').value=10
      if($('format').value==='webm')$('sound').value='opus128'
    }
    if(e.target.id==='target'&&e.target.value)$('threshold').value=0
    if(e.target.name==='q')$('quality').value=e.target.value
    if(['workers','threads','engine','gpuPolicy'].includes(e.target.id))$('resourceMode').value='manual'
    if(e.target.id==='engine')$('workers').value='1'
    if(!['engine','threads','workers'].includes(e.target.id)||!['archive','balanced','compact'].includes($('preset').value))$('preset').value=''
    syncSettings()
  })
  syncSettings()
}
