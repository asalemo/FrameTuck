function setupServices(){
  const toggle=$('notifications')
  try{toggle.checked=localStorage.getItem('frametuck.notify')==='true'}catch{}
  toggle.onchange=()=>{
    try{localStorage.setItem('frametuck.notify',String(toggle.checked))}catch{}
    if(toggle.checked)sendNotice(t('Notifications système')+' · FrameTuck')
  }
}
function sendNotice(message){
  if(!$('notifications').checked)return
  invoke('notify_batch',{message}).catch(e=>{
    $('notifications').title=t(String(e))
    if(!busy)status($('status').textContent+' · '+t(String(e)))
  })
}
async function diagnosticReport(){
  if(busy)return
  const sum=fn=>sessions.reduce((n,j)=>n+fn(j),0)
  const counts={completed:sum(j=>j.copies||0),failed:sum(j=>j.failures||0),pending:sum(j=>j.pending.length)}
  lock(true,false)
  try{
    const preview=await invoke('health_report',{counts,save:false})
    panel(t('Diagnostic'))
    element('p',t('Sans noms de fichiers ni chemins. Aucun envoi automatique.'))
    const save=element('button',t('Exporter')+' · JSON',$('details'),'accent')
    save.id='exportReport'
    const result=element('small','')
    const body=element('pre',JSON.stringify(preview,null,2))
    body.id='reportBody'
    save.onclick=async()=>{
      save.disabled=true
      try{result.textContent=await invoke('health_report',{counts,save:true})||''}
      catch(e){result.textContent=t(String(e))}
      finally{save.disabled=false}
    }
  }catch(e){status(t(String(e)))}
  finally{lock(false)}
}
function updatePanel(){
  panel(t('Mises à jour'))
  element('p',t('FrameTuck recherche les mises à jour à votre demande. Vous choisissez quand les installer.'))
  const source=element('details','')
  element('summary',t('Avancé'),source)
  const label=element('label',t('Dépôt GitHub'),source)
  const repo=element('input','',label)
  repo.type='text';repo.id='repository';repo.placeholder='asalemo/FrameTuck';repo.autocomplete='off'
  repo.value=repo.placeholder
  repo.dir='ltr'
  try{repo.value=localStorage.getItem('frametuck.repository')||repo.placeholder}catch{}
  if(repo.value.trim().toLowerCase()==='asalemo/fremtok'){
    repo.value=repo.placeholder
    try{localStorage.removeItem('frametuck.repository')}catch{}
  }
  source.open=repo.value!==repo.placeholder
  const check=element('button',t('Vérifier la version'),$('details'),'accent')
  check.id='checkRelease'
  const result=element('div','')
  repo.oninput=()=>{
    result.replaceChildren()
    check.disabled=!repo.value.trim()
    if(check.disabled)try{localStorage.removeItem('frametuck.repository')}catch{}
  }
  repo.oninput()
  check.onclick=async()=>{
    const name=repo.value.trim()
    repo.disabled=check.disabled=true
    result.textContent=t('Vérification')
    try{
      const data=await invoke('check_release',{repo:name})
      try{localStorage.setItem('frametuck.repository',name)}catch{}
      result.textContent=''
      element('p',t(data.available?'Nouvelle version':'À jour')+' · '+data.installed+(data.available?' → '+data.latest:''),result)
      if(data.available){
        const open=element('button',t('Ouvrir sur GitHub'),result)
        open.id='openRelease'
        open.onclick=async()=>{
          try{await invoke('release_page',{repo:name})}
          catch(e){element('small',t(String(e)),result,'error')}
        }
      }
    }catch(e){result.textContent=t(String(e))}
    finally{repo.disabled=check.disabled=false}
  }
}
