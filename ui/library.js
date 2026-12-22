const catalog=[]
const visibleRows=()=>catalog.filter(r=>!r.video.error&&!r.video.changedTo&&!r.row.hidden)
function duration(seconds){
  const n=Math.floor(seconds||0)
  return [Math.floor(n/3600),Math.floor(n/60)%60,n%60].map(v=>String(v).padStart(2,'0')).join(':')
}
const bitrate=v=>v.seconds?v.size*8/v.seconds:0
const normalize=text=>text.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase()
const pendingImages=new Set()
let loadingImages=0
const thumbnails=new IntersectionObserver(entries=>{
  for(const entry of entries){
    if(entry.isIntersecting)pendingImages.add(entry.target)
    else pendingImages.delete(entry.target)
  }
  loadVisible()
},{root:document.querySelector('.list'),rootMargin:'90px'})
async function loadVisible(){
  if(busy||!scanned||loadingImages>=2)return
  const image=pendingImages.values().next().value
  if(!image)return
  pendingImages.delete(image)
  if(!image.isConnected||image.closest('.row')?.hidden){queueMicrotask(loadVisible);return}
  loadingImages++
  thumbnails.unobserve(image)
  loadVisible()
  try{
    const url=await invoke('thumbnail',{id:Number(image.dataset.id)})
    if(image.isConnected&&url){
      image.src=url
      const other=rows.get(Number(image.dataset.id))?.row.querySelector('img')
      if(other&&other!==image)other.src=url
    }
  }catch{image.title=t('Miniature indisponible')}
  finally{loadingImages--;loadVisible()}
}
function resetLibrary(){
  thumbnails.disconnect();pendingImages.clear();catalog.length=0
  $('search').value='';$('filter').value='all';$('sort').value='name'
  $('sourceCodec').length=1
  $('filters').hidden=$('stats').hidden=$('noMatch').hidden=true
}
function showLibrary(){
  if(!catalog.length)return
  $('filters').hidden=$('stats').hidden=false
  const source=$('sourceCodec').value
  $('sourceCodec').length=1
  for(const codec of [...new Set([...rows.values()].map(r=>r.video.codec))].sort()){
    $('sourceCodec').add(new Option(codec.toUpperCase(),codec))
  }
  $('sourceCodec').value=source
  filterLibrary(true)
  for(const {row} of rows.values())if(!row.querySelector('img').src)thumbnails.observe(row.querySelector('img'))
}
function filterLibrary(sort=false){
  const needle=normalize($('search').value)
  const filter=$('filter').value
  const codec=$('sourceCodec').value
  const key=$('sort').value
  if(sort){
    const collator=new Intl.Collator(locale,{numeric:true})
    const value=v=>key==='rate'?bitrate(v):v[key]||0
    if(key!=='manual')catalog.sort((a,b)=>(key==='name'?0:value(b.video)-value(a.video))||collator.compare(a.video.name,b.video.name))
    const fragment=document.createDocumentFragment()
    for(const entry of catalog)fragment.append(entry.row)
    $('rows').append(fragment)
  }
  let shown=0
  for(const {video,row,box} of catalog){
    const match=filter==='all'||(filter==='recommended'&&video.recommended)||(filter==='selected'&&box.checked)||(filter==='large'&&video.size>2**30)||(filter==='excluded'&&video.error)
    row.hidden=!match||!!(codec&&video.codec!==codec)||!normalize(video.name).includes(needle)
    if(!row.hidden)shown++
  }
  $('total').textContent=shown+' / '+catalog.length+t(' fichiers')
  $('noMatch').hidden=!!shown
  refresh()
}
function showStats(){
  panel(t('Statistiques du dossier'))
  const videos=[...rows.values()].map(r=>r.video)
  const size=videos.reduce((n,v)=>n+v.size,0)
  const seconds=videos.reduce((n,v)=>n+(v.seconds||0),0)
  const group=element('div','',$('details'),'numbers')
  for(const [label,value] of [[t('Compatibles'),videos.length],[t('Taille cumulée'),bytes(size)],[t('Durée totale'),duration(seconds)]]){
    element('strong',value,element('div',label,group))
  }
  element('p',quantity(catalog.length-videos.length,' exclusion(s) · ')+quantity(videos.filter(v=>v.recommended).length,' conseillée(s) · Calcul sur le dossier complet, hors copies.'))
  element('h3',t('Répartition du volume par codec'))
  const codecs=new Map()
  for(const v of videos)codecs.set(v.codec,(codecs.get(v.codec)||0)+v.size)
  for(const [codec,n] of [...codecs].sort((a,b)=>b[1]-a[1])){
    element('span',codec.toUpperCase()+' · '+bytes(n)+' · '+Math.round(n*100/size)+' %')
    element('div','',element('div','',$('details'),'bar')).style.width=(n*100/size)+'%'
  }
}
function setupLibrary(){
  $('search').oninput=()=>filterLibrary()
  $('filter').onchange=$('sourceCodec').onchange=()=>filterLibrary()
  $('sort').onchange=()=>filterLibrary(true)
  $('stats').onclick=showStats
}
