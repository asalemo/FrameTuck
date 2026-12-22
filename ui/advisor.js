// Stratify large selections by pixel rate and bitrate. Only twelve candidates
// need a brightness/motion probe, then at most five go through each encoder.
const pixelsPerSecond=v=>v.w*v.h*(v.fps||25)
function representatives(videos,limit,signals){
  const features=v=>[Math.log2(pixelsPerSecond(v)),Math.log2(1+bitrate(v)),Math.log2(1+v.seconds)*.3]
  function difference(a,b){
    const x=features(a),y=features(b)
    let d=x.reduce((s,n,i)=>s+(n-y[i])**2,0)+(a.codec===b.codec?0:1)
    const p=signals.get(a),q=signals.get(b)
    if(p?.light!=null&&q?.light!=null)d+=((p.light-q.light)/40)**2
    if(p?.motion!=null&&q?.motion!=null)d+=(Math.log2(1+p.motion)-Math.log2(1+q.motion))**2
    return d
  }
  const pool=Array.from(signals.keys())
  const sample=[pool[Math.floor(pool.length/2)]]
  while(sample.length<Math.min(limit,pool.length)){
    const spread=v=>Math.min(...sample.map(a=>difference(a,v)))
    const rest=pool.filter(v=>!sample.includes(v))
    sample.push(rest.reduce((best,v)=>spread(v)>spread(best)?v:best))
  }
  const groups=new Map(sample.map(v=>[v,[]]))
  for(const video of videos){
    const closest=groups.has(video)?video:sample.reduce((best,v)=>difference(v,video)<difference(best,video)?v:best)
    groups.get(closest).push(video)
  }
  return groups
}
async function chooseExamples(videos,limit){
  const sorted=videos.slice().sort((a,b)=>pixelsPerSecond(a)*bitrate(a)-pixelsPerSecond(b)*bitrate(b))
  const candidates=sorted.length<=12?sorted:Array.from({length:12},(_,i)=>sorted[Math.round(i*(sorted.length-1)/11)])
  const metrics=candidates.length<=limit?[]:await invoke('scene_signals',{ids:candidates.map(v=>v.id)})
  return representatives(videos,limit,new Map(candidates.map((v,i)=>[v,metrics[i]])))
}
function outputWork(v,opts){
  let w=v.w,h=v.h
  const transform=opts.transform||{}
  if(transform.crop){
    const [x,y]=transform.crop.split(':').map(Number)
    if(w/h>x/y)w=h*x/y
    else h=w*y/x
  }
  const scale=opts.limit?Math.min(1,opts.limit/Math.min(w,h),Math.floor(opts.limit*16/9)/Math.max(w,h)):1
  return Math.max(1,w*h*scale**2*(v.seconds||1)*Math.min(v.fps||25,transform.fps||Infinity))
}
function adviceProjection(groups,profile){
  let lowSize=0,highSize=0,size=0,lowTime=0,highTime=0,time=0,worst=null
  const issues=[],modes=new Set()
  let complete=true,eligible=true
  for(const [video,group] of groups){
    const {result:r,impact}=profile.data.get(video.id)||{}
    if(!r?.samples?.length||r.error){
      issues.push(video.name+' · '+t(r?.error||'Arrêté'))
      complete=eligible=false
      continue
    }
    modes.add(r.mode.toUpperCase())
    const lost=impact?.audit?.tracks?.some(track=>track.action==='removed')
    if(!r.accepted||impact?.risk||impact?.audit?.blocked||lost){
      eligible=false
      issues.push(video.name+' · '+t(!r.accepted?r.state:lost?'À vérifier':'Risque de perte de qualité'))
    }
    if(!worst||r.score<worst.score)worst={video,score:r.score,at:r.worst,metric:r.metric}
    // Project serial encoder time by duration and output pixel rate. Fixed-size
    // presets have a per-file ceiling independent of the clip duration.
    const workload=v=>outputWork(v,profile.opts)
    const weight=group.reduce((sum,v)=>sum+workload(v),0)/workload(video)
    const scale=profile.opts.target?group.length:weight
    const sizes=r.samples.map(s=>s.bytes),times=r.samples.map(s=>s.seconds)
    lowSize+=Math.min(r.estimated,...sizes)*scale
    highSize+=Math.max(r.estimated,...sizes)*scale
    size+=r.estimated*scale
    lowTime+=Math.min(r.elapsed,...times)*weight
    highTime+=Math.max(r.elapsed,...times)*weight
    time+=r.elapsed*weight
  }
  return {lowSize,highSize,size,lowTime,highTime,time,worst,issues,complete,eligible,modes}
}
function advisorPanel(){
  if($('advisor').disabled)return
  const videos=selected().map(r=>r.video)
  panel(t('Aide au choix'))
  element('p',t('Compare 2 à 4 profils sur les mêmes passages, sans créer de copies.'))
  const label=element('label','',$('details'),'backupChoice')
  element('b',t('Vidéos témoins'),label)
  const limit=element('select','',label)
  for(let i=1;i<=Math.min(videos.length,5);i++)limit.add(new Option(i+' / '+videos.length,i))
  limit.value=Math.min(videos.length,3)
  const choices=[]
  const list=element('div','',$('details'),'advisorChoices')
  for(const opt of $('preset').options){
    if(!opt.value||opt.disabled||presetOptions(opt.value).codec==='copy')continue
    const card=element('label','',list,'backupChoice')
    const box=element('input','',card)
    box.type='checkbox'
    box.checked=['archive','share','mobile'].includes(opt.value)
    const opts=presetOptions(opt.value)
    const detail=element('div','',card)
    element('strong',opt.textContent,detail)
    element('small',profileSummary(opts),detail)
    choices.push({box,key:opt.value,name:opt.textContent,opts,data:new Map()})
  }
  const run=element('button',t('Comparer'),$('details'),'accent')
  run.id='runAdvice'
  const chosen=()=>choices.filter(profile=>profile.box.checked)
  list.onchange=()=>{run.disabled=chosen().length<2||chosen().length>4}
  list.onchange()
  run.onclick=()=>runAdvice(videos,+limit.value,chosen())
}
async function runAdvice(videos,limit,choices){
  if(busy||watchMode)return
  $('panel').close()
  lock(true);progress.removeAttribute('value');status(t('Vidéos témoins')+' · '+t('Analyse en cours…'))
  let groups,stopped=false,done=0
  try{
    groups=await chooseExamples(videos,limit)
    if($('stop').disabled)return
    const ids=Array.from(groups.keys(),v=>v.id)
    const onEvent=new Channel(),total=ids.length*choices.length
    progress.value=0
    onEvent.onmessage=({id,index,result,impact})=>{
      const choice=choices[index]
      choice.data.set(id,{result,impact})
      progress.value=100*++done/total
      status(t('Aide au choix')+' · '+done+' / '+total+' · '+choice.name)
    }
    stopped=await invoke('advise',{ids,profiles:choices.map(p=>p.opts),onEvent})
  }catch(e){status(t(String(e)));return}
  finally{lock(false)}
  if(stopped){status(t('Arrêté'));return}
  status(t('Aperçu terminé · Aucune copie enregistrée'))
  const total=videos.reduce((sum,v)=>sum+v.size,0)
  const results=choices.map(p=>({...p,...adviceProjection(groups,p)}))
  const best=results.filter(p=>p.eligible&&p.worst?.metric!=="VMAF"&&p.worst?.score>=.95&&p.size<total).sort((a,b)=>a.size-b.size)[0]
  const show=()=>{
    panel(t('Aide au choix'))
    element('strong',quantity(videos.length,' fichier(s)')+' · '+bytes(total))
    element('small',t('Vidéos témoins')+' · '+Array.from(groups.keys(),v=>v.name).join('  ·  '))
    if(best)element('p',t('Plus petite estimation avec SSIM ≥ 0,95')+' · '+best.name,$('details'),'bestAdvice')
    element('small',t('Fourchettes indicatives en série, hors vérification. Le SSIM dépend de la résolution.'))
    const grid=element('div','',$('details'),'advisorChoices')
    const clock=s=>duration(Math.ceil(s))
    for(const entry of results){
      const card=element('div','',grid,'adviceResult'+(best===entry?' recommended':''))
      element('strong',entry.name,card)
      element('small',Array.from(entry.modes).join(' / ')+' · '+(entry.opts.limit?entry.opts.limit+'p':t('Originale')),card)
      if(entry.complete){
        element('b','≈ '+bytes(entry.size),card)
        element('small',bytes(entry.lowSize)+' – '+bytes(entry.highSize),card)
        element('b','≈ '+clock(entry.time),card)
        element('small',clock(entry.lowTime)+' – '+clock(entry.highTime),card)
      }
      for(const issue of entry.issues)element('small',issue,card,'warning')
      if(entry.worst){
        const {video,at,score}=entry.worst
        element('small',video.name+' · '+(entry.worst.metric==='VMAF'?'VMAF ':'SSIM min. ')+score.toFixed(3),card)
        const worst=element('button',t('Passage')+' · '+duration(at),card,'link worst')
        worst.onclick=async()=>{
          await inspectFrame(video,[],entry.key,at)
          if(!$('panel').open)return show()
          element('button',t('Aide au choix'),$('details')).onclick=show
        }
      }
      const use=element('button',t('Utiliser ce profil'),card,'useProfile')
      use.disabled=!entry.complete
      use.onclick=()=>{
        clearEstimates()
        applySettings(entry.opts)
        $('preset').value=entry.key
        $('panel').close()
        $('videoTab').click()
        status(t('Profil appliqué')+' · '+entry.name+' · ≈ '+clock(entry.time)+' '+t('en série'))
      }
    }
  }
  show()
}
function setupAdvisor(){$('advisor').onclick=advisorPanel}
