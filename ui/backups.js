// Receipts are kept per job. A trash operation never counts as reclaimed space.
const activeReceipt=r=>!r.restored&&!r.trashed
const signedBytes=n=>(n<0?'−':n>0?'+':'')+bytes(Math.abs(n))
function diskSummary(job,parent,now){
  const block=element('div','',parent,'diskSummary')
  const stat=(title,value)=>{
    const cell=element('div','',block)
    element('small',t(title),cell)
    element('strong',value,cell)
  }
  if(job.sourceBytes!=null){
    stat('Originaux',bytes(job.sourceBytes))
    stat('Conversions',bytes(job.sourceBytes-job.saved))
  }
  stat(job.saved<0?'Augmentation de taille':'Réduction de taille',bytes(Math.abs(job.saved)))
  for(const start of job.spaceBefore||[]){
    const end=job.spaceAfter?.find(d=>d.volume===start.volume)
    const current=now.get(start.volume)
    const row=element('div','',parent,'volume')
    element('b',start.volume||start.path||'?',row)
    const free=value=>value==null?'?':bytes(value)
    const delta=value=>start.free==null||value==null?'?':signedBytes(value-start.free)
    element('small',t('Espace libre')+' · '+free(start.free)+' → '+free(end?.free)+'  ('+delta(end?.free)+')',row)
    if(current!=null)element('small',t('Maintenant')+' · '+free(current)+'  ('+delta(current)+')',row)
  }
}
function afterRestore(job,receipt){
  recordPath(job,receipt.target,receipt.source)
  markChanged(receipt.target,receipt.source)
  for(const {video,state} of rows.values())if(fileKey(video.changedTo)===fileKey(receipt.source)){
    state.render=()=>{state.textContent=t('Original restauré')};state.render()
  }
}
async function backupManager(notices=[]){
  if(busy)return
  $('panel').close()
  const jobs=sessions.filter(j=>j.copies||j.replacements?.length)
  const receipts=jobs.flatMap(j=>j.replacements||[])
  const entries=new Map(),now=new Map()
  lock(true,false)
  try{
    const paths=[...new Set(jobs.flatMap(job=>(job.spaceAfter||[]).map(d=>Array.isArray(d.path)?d.path[0]:d.path)).filter(Boolean))]
    if(receipts.length||paths.length){
      const {entries:inventory,volumes}=await invoke('backup_inventory',{receipts,paths})
      for(const [volume,free] of Object.entries(volumes))now.set(volume,free)
      receipts.forEach((r,i)=>entries.set(r,inventory[i]||{missing:true}))
    }
  }catch(e){status(t(String(e)));return}
  finally{lock(false)}
  panel(t('Sauvegardes'))
  element('p',t('La corbeille peut garder les fichiers sur le disque. Les variations incluent les autres applications.'))
  for(const message of notices)element('small',message,$('details'),'warning')
  const relink=element('button',t('Retrouver une sauvegarde')+' · _FrameTuck/Originals/FrameTuck-…',$('details'),'link reconnect')
  relink.id='reconnect'
  relink.disabled=!!watchMode||conflicted
  relink.onclick=reconnectBackup
  if(!jobs.length){element('p',t('Aucun traitement enregistré.'));return}
  const actions=element('div','',$('details'),'batchActions')
  const count=element('strong','',actions)
  const restore=element('button',t('Restaurer'),actions,'accent')
  restore.id='restoreBatch'
  const trash=element('button',t('Mettre à la corbeille'),actions)
  trash.id='trashBatch'
  const picks=[],groups=[]
  const chosen=()=>picks.filter(p=>p.box.checked&&!p.box.disabled)
  const refreshSelection=()=>{
    const items=chosen()
    count.textContent=quantity(items.length,' sélectionné(s) · ')+bytes(items.reduce((sum,p)=>sum+p.size,0))
    restore.disabled=trash.disabled=busy||!!watchMode||!items.length||conflicted
    for(const {all,boxes} of groups){
      const n=boxes.filter(b=>b.checked).length
      all.disabled=!boxes.length
      all.checked=n>0&&n===boxes.length
      all.indeterminate=n>0&&n<boxes.length
    }
  }
  for(const job of jobs){
    const block=element('div','',$('details'),'backupJob')
    element('strong',new Date(job.at).toLocaleString(locale)+' · '+job.folder,block)
    diskSummary(job,block,now)
    const byDisk=new Map(),boxes=[]
    for(const receipt of job.replacements||[]){
      const meta=entries.get(receipt)
      const volume=meta.volume||'?'
      if(!byDisk.has(volume))byDisk.set(volume,[])
      byDisk.get(volume).push({receipt,meta})
    }
    if(!byDisk.size)continue
    const label=element('label','',block,'backupChoice')
    const all=element('input','',label,'backupAll')
    all.type='checkbox'
    element('b',t('Tout cocher'),label)
    all.onchange=()=>{for(const box of boxes)box.checked=all.checked;refreshSelection()}
    groups.push({all,boxes})
    for(const [volume,list] of byDisk){
      const total=list.reduce((n,{meta,receipt})=>n+(activeReceipt(receipt)?meta.original||0:0),0)
      element('small',volume+' · '+t('Sauvegardes')+' · '+bytes(total),block)
      for(const {receipt,meta} of list){
        const row=element('div','',block,'backupChoice')
        const box=element('input','',row,'backupPick')
        box.type='checkbox'
        box.disabled=!!watchMode||!activeReceipt(receipt)||meta.missing
        box.setAttribute('aria-label',receipt.source)
        const info=element('div','',row)
        element('b',receipt.source,info)
        const state=receipt.restored?'Original restauré':receipt.trashed?'Corbeille':meta.missing?'Sauvegarde inaccessible':''
        element('small',state?t(state):bytes(meta.original)+' → '+bytes(meta.converted)+' · '+receipt.target,info,meta.missing&&activeReceipt(receipt)?'warning':'')
        if(!box.disabled){
          element('small',receipt.backup,info)
          if(receipt.recycleAt){
            const keep=element('button',t('Annuler')+' · '+t('Corbeille')+' · '+new Date(receipt.recycleAt).toLocaleDateString(locale),info,'link')
            keep.onclick=()=>{delete receipt.recycleAt;persist();keep.remove()}
          }
          boxes.push(box)
          picks.push({box,job,receipt,size:meta.original})
          box.onchange=refreshSelection
          const show=element('button',t('Voir la sauvegarde'),row,'link')
          show.onclick=async()=>{try{await invoke('show_backup',{receipt})}catch(e){element('small',t(String(e)),info,'error')}}
        }
      }
    }
  }
  refreshSelection()
  restore.onclick=()=>confirmRecovery(chosen(),'restore')
  trash.onclick=()=>confirmRecovery(chosen(),'trash')
}
function confirmRecovery(items,action){
  if(busy||watchMode||!items.length)return
  const trash=action==='trash'
  panel(t(trash?'Mettre à la corbeille':'Restaurer'))
  element('p',t(trash?'Après cette action, restaure les originaux depuis la corbeille du système.':'La version convertie sera conservée dans _FrameTuck/Conversions.'),$('details'),'warning')
  element('strong',quantity(items.length,' fichier(s)')+' · '+bytes(items.reduce((s,p)=>s+p.size,0)))
  const list=element('div','',$('details'),'impactList')
  for(const {receipt} of items)element('small',trash?receipt.backup:receipt.source,list)
  const actions=element('div','',$('details'),'actions')
  element('button',t('Annuler'),actions).onclick=()=>backupManager()
  const confirm=element('button',t('Confirmer'),actions,trash?'danger':'accent')
  confirm.id='confirmBackup'
  confirm.onclick=async()=>{
    if(busy||watchMode||conflicted)return
    $('panel').close()
    lock(true);progress.value=0;status(t('Vérification'))
    const onEvent=new Channel(),notices=[]
    let done=0,success=0
    onEvent.onmessage=({index,error,trashed,restored})=>{
      const {job,receipt}=items[index]
      if(error)notices.push(receipt.source+' · '+t(error))
      if(trashed)receipt.trashed=true
      if(restored){receipt.restored=restored;afterRestore(job,receipt)}
      if(trashed||restored){success++;persist()}
      progress.value=100*++done/items.length
      status(t('Vérification')+' · '+done+' / '+items.length)
    }
    try{
      const stopped=await invoke('backup_batch',{receipts:items.map(item=>item.receipt),action,confirmed:true,onEvent})
      if(stopped)notices.push(t('Arrêté'))
      status((stopped?t('Arrêté'):t(trash?'Corbeille':'Original restauré'))+' · '+success+' / '+items.length)
    }catch(e){notices.push(t(String(e)))}
    finally{lock(false)}
    await backupManager(notices)
  }
}
async function reconnectBackup(){
  if(busy||watchMode||conflicted)return
  $('panel').close()
  lock(true,false)
  const notices=[]
  try{
    const slot=await invoke('choose',{file:false})
    if(slot){
      lock(true)
      progress.removeAttribute('value')
      status(t('Vérification'))
      const receipt=await invoke('recover_backup',{slot})
      const existing=sessions.flatMap(job=>job.replacements||[]).find(r=>fileKey(r.backup)===fileKey(receipt.backup)&&activeReceipt(r))
      if(!existing){
        sessions.unshift({at:Date.now(),key:crypto.randomUUID?.()||String(Date.now()),folder:receipt.source,
          recovered:true,replace:true,replacements:[receipt],options:{},pending:[],copies:1,failures:0,errors:[],
          sourceBytes:receipt.original_bytes,saved:receipt.original_bytes-receipt.converted_bytes})
        persist()
      }
      status(t('Sauvegardes')+' · '+receipt.source)
    }
  }catch(e){notices.push(t(String(e)));status(t(String(e)))}
  finally{lock(false)}
  await backupManager(notices)
}

// Expiry is opt-in per new receipt. Recycling uses the same two-file
// integrity checks as a manual action and never falls back to deletion.
async function recycleExpired(){
 if(busy||watchMode||conflicted||queueRevision===null)return
 const now=Date.now()
 const due=sessions.flatMap(job=>job.replacements||[]).filter(r=>activeReceipt(r)&&Number.isSafeInteger(r.recycleAt)&&r.recycleAt>0&&r.recycleAt<=now)
 if(!due.length)return
 const onEvent=new Channel()
 onEvent.onmessage=({index,trashed,error})=>{
   if(trashed){due[index].trashed=true;persist()}
   if(error)status(t('Sauvegardes')+' · '+String(error))
 }
 lock(true)
 try{await invoke('backup_batch',{receipts:due,action:'trash',confirmed:true,onEvent})}
 catch(e){status(String(e))}
 finally{lock(false)}
}
