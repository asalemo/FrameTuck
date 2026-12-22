// Replacement is a one-batch decision. It never belongs to a preset.
let backupBase=null
const replacingFiles=()=>['backup','permanent'].includes($('replaceOriginals').value)
const permanentMode=()=>$('replaceOriginals').value==='permanent'
function resetReplacement(){
 $('replaceOriginals').value='copy'
 backupBase=null
 $('expiry').value='0'
}
function backupPath(base){
 const path=outputPath(base)
 return path+(path.includes('\\')?'\\':'/')+'Originals'
}
function setupReplacement(){
 resetReplacement()
 $('backupChoose').onclick=async()=>{
  if(busy)return
  try{const dir=await invoke('choose',{file:false});if(dir)backupBase=dir}
  catch(e){status(String(e))}
  syncReplacement()
 }
 $('backupReset').onclick=()=>{backupBase=null;syncReplacement()}
 $('replaceOriginals').onchange=()=>{
   if(output&&replacingFiles())setOutput(null)
   if($('replaceOriginals').value!=='backup'){backupBase=null;$('expiry').value='0'}
   syncReplacement();refresh()
 }
 syncReplacement()
}
function syncReplacement(){
  scheduleSpace()
  const control=$('replaceOriginals')
  if(output||watchMode)resetReplacement()
  const chosen=replacingFiles()
  $('backupOptions').hidden=control.value!=='backup'
  $('backupReset').hidden=!backupBase
  $('backupWhere').textContent=backupBase?backupPath(backupBase):t('À côté de chaque vidéo')+' · '+backupPath(null)
  for(const key of ['backupChoose','backupReset','expiry'])$(key).disabled=busy
  $('replaceHelp').textContent=permanentMode()?t('Sans sauvegarde ni corbeille. Cette action est irréversible.'):t('La sauvegarde occupe de la place jusqu’à sa suppression.')
  control.disabled=busy||!!watchMode
  $('replaceHelp').classList.toggle('error',permanentMode())
  $('destination').disabled=busy||!!watchMode||chosen
  $('resetOutput').disabled=busy||!!watchMode
  $('normalOutput').hidden=chosen
  $('replaceHelp').hidden=!chosen
  $('replaceConflict').hidden=!output
  $('start').classList.toggle('replaceAction',chosen)
}
// Windows accepts mixed separators, including paths from the command line.
const fileKey=p=>/Win/.test(navigator.platform)?p?.replaceAll('\\','/'):p
function changePaths(paths,from,to){
  if(!paths)return paths
  return paths.map(p=>fileKey(p)===fileKey(from)?to:p)
}
function recordPath(job,from,to){
  if(!job.files)return
  job.files=changePaths(job.files,from,to)
  job.folder=job.files.join('  |  ')
}
function markChanged(from,to){
  scanComplete=false
  if(explicitPaths&&scanned===$('path').value){
    explicitPaths=changePaths(explicitPaths,from,to)
    scanned=$('path').value=explicitPaths.join('  |  ')
  }
  for(const entry of rows.values()){
    const {video,row,box}=entry
    if(fileKey(video.source)!==fileKey(from)&&fileKey(video.changedTo)!==fileKey(from))continue
    video.changedTo=to
    box.checked=false
    for(const node of row.querySelectorAll('input,button')){
      node.dataset.invalid='true'
      node.disabled=true
    }
    const label=row.querySelector('.name')
    label.textContent=to.split(/[\\/]/).pop()
    row.title=to
    row.querySelector('.sub').textContent=t('Réanalyse nécessaire')
    row.querySelector('.trackInfo')?.remove()
    const img=row.querySelector('img')
    if(img){thumbnails.unobserve(img);pendingImages.delete(img);img.hidden=true}
    row.querySelector('.preview').hidden=true
    row.querySelector('.viewClip').hidden=true
  }
}
function recoveryList(job,parent){
  if(!job.replacements?.length)return
  const details=element('details','',parent,'backups')
  element('summary',t('Sauvegardes')+' · '+job.replacements.length,details)
  for(const receipt of job.replacements){
    const block=element('div','',details,'receipt')
    element('strong',receipt.target,block)
    if(receipt.trashed){element('small',t('Corbeille'),block);continue}
    if(receipt.restored){
      element('small',t('Original restauré')+' · '+receipt.source,block)
      element('small',t('Conversion')+' · '+receipt.restored,block)
      continue
    }
    element('small',receipt.backup,block)
    const actions=element('div','',block,'actions')
    const open=element('button',t('Voir la sauvegarde'),actions)
    open.onclick=async()=>{
      try{await invoke('show_backup',{receipt})}
      catch(e){element('small',t(String(e)),block,'error')}
    }
    const restore=element('button',t('Restaurer l’original'),actions)
    restore.disabled=busy||!!watchMode
    restore.onclick=()=>{
      panel(t('Restaurer l’original'))
      element('strong',receipt.source)
      element('p',t('La version convertie sera conservée dans _FrameTuck/Conversions.'))
      element('small',receipt.target)
      const confirm=element('button',t('Confirmer'),$('details'),'accent')
      confirm.id='confirmRestore'
      confirm.onclick=async()=>{
        $('panel').close()
        lock(true)
        progress.removeAttribute('value')
        status(t('Vérification'))
        try{
          receipt.restored=await invoke('restore_original',{receipt})
          afterRestore(job,receipt)
          persist()
          status(t('Original restauré')+' · '+receipt.source)
        }catch(e){status(t(String(e)))}
        finally{lock(false)}
      }
    }
  }
}
