// Include dependencies of the local build even when the crate omits a license file.
import {execFileSync} from 'node:child_process'
import {readFileSync,readdirSync,writeFileSync} from 'node:fs'
import {dirname,join} from 'node:path'
import {fileURLToPath} from 'node:url'
const cwd=fileURLToPath(new URL('../',import.meta.url))
const run=(exe,args)=>execFileSync(exe,args,{cwd,encoding:'utf8',windowsHide:true,maxBuffer:40*1024*1024})
const host=run('rustc',['-vV']).match(/^host: (.+)$/m)[1].trim()
const metadata=JSON.parse(run('cargo',['metadata','--locked','--format-version','1','--filter-platform',host]))
const content=new Map()
const list=['FrameTuck • Rust dependency inventory • '+host,
 'Includes build tools. License identifiers come from Cargo metadata.',
 'The referenced crates are used without source modifications. Each entry links to its source distribution.',
 'This inventory includes license files shipped in the crates. Check upstream notices before public redistribution.',
 'FFmpeg and FFprobe are external programs. See https://ffmpeg.org/legal.html','']
const missing=[]
for(const pkg of metadata.packages.filter(p=>p.source).sort((a,b)=>a.name.localeCompare(b.name,'en'))){
 const base=dirname(pkg.manifest_path)
 const refs=[]
 for(const name of readdirSync(base,{withFileTypes:true}).filter(f=>f.isFile()&&/^(COPYING|LICENSE|UNLICENSE|NOTICE|LICENCE)/i.test(f.name)).map(f=>f.name).sort()){
   const text=readFileSync(join(base,name),'utf8').replaceAll('\r','').trim()
   if(!text)continue
   if(!content.has(text))content.set(text,content.size+1)
   refs.push('['+content.get(text)+']')
 }
 const id=pkg.name+' '+pkg.version
 if(!refs.length)missing.push(id)
 list.push(id+' — '+(pkg.license||'see upstream license')+' '+(refs.join(' ')||'[upstream]'),
  'https://crates.io/crates/'+pkg.name+'/'+pkg.version)
}
list.push('','No standalone license file at the top level of these archives',...missing)
for(const [text,id] of content)list.push('','========= ['+id+'] =========',text)
for(const [file,title] of [['Inter','Inter via @fontsource-variable/inter 5.3.2'],['Tabler','Tabler Icons 3.57.0']]){
  list.push('',title,readFileSync(join(cwd,'ui/assets/'+file+'-LICENSE.txt'),'utf8').trim())
}
writeFileSync(join(cwd,'THIRD-PARTY-NOTICES.txt'),list.join('\n')+'\n')
console.log('Rust dependency notices '+content.size+' unique texts, '+missing.length+' upstream checks')

