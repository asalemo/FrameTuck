// A short, repeatable track-selection fixture. No personal media is read.
import {spawnSync} from 'node:child_process'
import {existsSync,mkdirSync,writeFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
const cwd=fileURLToPath(new URL('../',import.meta.url))
for(const folder of ['target','Essai/Portrait'])mkdirSync(new URL('../'+folder,import.meta.url),{recursive:true})
for(const [file,input,quality] of [
  ['01 - Mouvement.mp4','testsrc2=s=1280x720:r=30:d=10','5'],
  ['Portrait/02 - Couleurs.mkv','testsrc2=s=540x960:r=24:d=8','8'],
  ['03 - Mire compacte.mp4','smptebars=s=320x180:r=15:d=4','28']
]){
  if(existsSync(cwd+'Essai/'+file))continue
  const p=spawnSync('ffmpeg',['-v','error','-nostdin','-n','-f','lavfi','-i',input,'-c:v','libx264','-preset','ultrafast','-crf',quality,'Essai/'+file],{cwd,stdio:'inherit',windowsHide:true})
  if(p.error)throw p.error
  if(p.status!==0)process.exit(1)
}
if(existsSync(cwd+'Essai/04 - Pistes.mkv'))process.exit(0)
const subtitle='target/sample-bilingual.srt'
writeFileSync(new URL('../'+subtitle,import.meta.url),'1\n00:00:00,300 --> 00:00:03,600\nFrameTuck · Sous-titres forcés\n\n')
const result=spawnSync('ffmpeg',[
  '-v','error','-nostdin','-n',
  '-f','lavfi','-i','testsrc2=s=640x360:r=24:d=4',
  '-f','lavfi','-i','sine=frequency=330:d=4,volume=0.25',
  '-f','lavfi','-i','sine=frequency=440:d=4,volume=0.25',
  '-i',subtitle,'-map','0:v','-map','1:a','-map','2:a','-map','3:s',
  '-c:v','libx264','-preset','ultrafast','-crf','4','-c:a','aac','-c:s','srt',
  '-metadata:s:a:0','language=fra','-metadata:s:a:1','language=eng','-metadata:s:s:0','language=fra',
  '-disposition:s:0','forced','Essai/04 - Pistes.mkv'
],{cwd,stdio:'inherit',windowsHide:true})
if(result.error)throw result.error
process.exitCode=result.status??1
