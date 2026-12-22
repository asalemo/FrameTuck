use super::cmd;
use tauri::{Builder, Context, Manager, Wry, webview::PageLoadEvent};
use tauri::{Emitter, EventTarget, WebviewWindow};

use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
static EXPECTED: AtomicU8 = AtomicU8::new(0);

#[tauri::command]
pub fn report_test(step: String, window: WebviewWindow) {
    if let Some(path) = step.strip_prefix("drop=") {
        window
            .emit_to(
                EventTarget::labeled(window.label()),
                "tauri://drag-drop",
                serde_json::json!({"paths":[path],"position":{"x":200,"y":240}}),
            )
            .unwrap();
        return;
    }
    use std::io::Write;
    if let Some(value) = step.strip_prefix("expected=") {
        EXPECTED.store(value.parse().unwrap_or(255), SeqCst);
    }
    if let Ok(mut log) = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/integration.log"))
    {
        let _ = writeln!(log, "{step}");
    }
}

// Compile only for a hidden, self-contained WebView integration check.
pub fn configure(builder: Builder<Wry>, mut context: Context<Wry>) -> (Builder<Wry>, Context<Wry>) {
    context.config_mut().app.windows[0].visible = false;
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture.path().to_owned();
    assert!(
        cmd("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=1280x720:r=30:d=3",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "8"
            ])
            .arg(path.join("input.mkv"))
            .status()
            .unwrap()
            .success()
    );
    let nested = path.join("Portrait");
    std::fs::create_dir(&nested).unwrap();
    std::fs::copy(path.join("input.mkv"), nested.join("vidéo.mkv")).unwrap();
    let demo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Essai");
    if demo.join("01 - Mouvement.mp4").is_file() {
        std::fs::copy(demo.join("01 - Mouvement.mp4"), path.join("input.mkv")).unwrap();
        std::fs::copy(
            demo.join("Portrait/02 - Couleurs.mkv"),
            nested.join("vidéo.mkv"),
        )
        .unwrap();
        std::fs::copy(demo.join("03 - Mire compacte.mp4"), path.join("mire.mp4")).unwrap();
    }
    let mode = if std::env::var_os("FRAMETUCK_BACKGROUND").is_some() {
        "cpu"
    } else if std::env::var_os("TEST_GPU").is_some() {
        "dual"
    } else {
        "auto"
    };
    let script = format!(
        r#" (async()=>{{
        const trace=step=>window.__TAURI__.core.invoke('report_test',{{step:step+' '+document.querySelector('#status').textContent+' '+[...document.querySelectorAll('.state')].map(e=>e.textContent).join(' / ')}});
        try{{
        await trace('initial');
        if(!await window.dropReady)return;
        await window.initialScan;
        if ('{mode}'==='cpu') profileDefaults.engine='cpu';
        if(!document.querySelector('#health.ready')||document.querySelector('#panel').open)throw Error('startup failed');
        const languageTag = await window.__TAURI__.core.invoke('ui_language');
        await trace('startup-ok '+languageTag);
        await window.__TAURI__.core.invoke('report_test',{{step:'drop='+{}}});
        for(let i=0;i<100 && (!scanned||busy);i++) await new Promise(resolve=>setTimeout(resolve,50));
        if(selected().length!==1 || catalog.length!==1 || !document.querySelector('#watch').disabled)return;
        await trace('single-file');
        const invokeTest=window.__TAURI__.core.invoke;
        const raw=profilePayload("Smoke");
        const preset=await invokeTest('validate_profile',{{raw}});
        if(preset.name!=='Smoke')throw Error('profile roundtrip');
        const rejected=await invokeTest('validate_profile',{{raw:raw.replace('"minGain"','"minGian"')}}).then(()=>false,e=>String(e).includes("minGian"));
        if(!rejected)throw Error('profile validation');
        await showCommand();
        const cmd=document.querySelector('#commandText')?.value;
        if(!cmd?.includes(' compress --profile ')||!cmd.includes('.ftprofile')||!cmd.includes(' -- ')||cmd.includes('--replace'))throw Error('CLI preview');
        document.querySelector('#panel').close();
        await trace('profile-cli-ok');
        document.querySelector('#path').value='';
        explicitPaths=null;
        await window.initialScan;
        if (!document.querySelector('#path').value) {{
            document.querySelector('#path').value={};
            await scan();
        }}
        await trace('scan');
        if (document.querySelectorAll('.row input:checked').length !== 2) return;
        document.querySelector('#engine').value='cpu';
        document.querySelector('#codec').value='h264';
        studioSettings();
        await showEncoded();
        if(!studio.encoded||!studio.pair?.after)throw Error('studio preview');
        const previousFrame=studio.pair;
        const previousItem=studio.current;
        document.querySelector('#libraryToggle').click();
        document.querySelector('#studioTab').click();
        if(studio.current!==previousItem||studio.pair!==previousFrame||!studio.encoded)throw Error('studio resume');
        document.querySelector('#settingsToggle').click();
        document.querySelector('#studioCompare').click();
        if(!document.querySelector('#divider')||!document.querySelector('#inspector').offsetWidth)throw Error('studio compare');
        document.querySelector('#panel').close();
        await trace('studio-resume-compare-ok');
        showOriginal();
        await playScreen();
        const player=document.querySelector('#screenVideo');
        if(player.hidden||!player.videoWidth)throw Error('studio player');
        player.pause();
        document.querySelector('#hideInspector').click();
        await trace('studio-viewer-ok');
        document.querySelector('#libraryToggle').click();
        const language=document.querySelector('#lang');
        language.value='en'; language.dispatchEvent(new Event('change'));
        if(document.querySelector('#start').textContent!=='Compress')return;
        document.querySelector('#watch').click();
        if(document.querySelector('#autoWatch').checked)return;
        await document.querySelector('#enableWatch').onclick();
        if(document.querySelector('#watchInfo').hidden)return;
        await pollWatch();
        await stopWatch();
        if(!document.querySelector('#watchInfo').hidden)return;
        language.value='fr'; language.dispatchEvent(new Event('change'));
        await trace('watch-ok');
        document.querySelector('#codec').value='h264';
        document.querySelector('#engine').value='{mode}';
        document.querySelector('#threshold').value='93';
        await inspectHardware();await trace("hardware");
        if (document.querySelectorAll('#details strong').length<('{mode}'==='cpu'?1:2)) return;
        document.querySelector('#panel').close();
        await diagnosticReport();
        const report=JSON.parse(document.querySelector('#reportBody').textContent);
        if(!report.hardware?.test?.length||!report.ssim||JSON.stringify(report).includes('input.mkv'))throw Error('report failed');
        if('{mode}'==='cpu'&&report.hardware.test.some(t=>t.encoder!=='cpu'))throw Error('unexpected GPU diagnostic');
        document.querySelector('#panel').close();
        const pair=['share','convert'].map(key=>({{name:key,key,opts:{{...presetOptions(key),engine:'cpu'}},data:new Map()}}));
        await runAdvice(selected().map(r=>r.video),1,pair);
        if(document.querySelectorAll('.adviceResult').length!==2||!pair.every(p=>[...p.data.values()][0].result.elapsed>0))throw Error('advice failed');
        document.querySelector('#panel').close();
        await trace('diagnostic-and-advice-ok');
        await start(true);await trace("estimate");
        if (!document.querySelector('#status').textContent.includes('Aucune copie créée')) return;
        if (!selected().every(item=>item.state.textContent.includes('SSIM'))) return;
        const expected=selected().map(r=>r.state.textContent.startsWith('Conseillé'));
        await inspectFrame(selected()[0].video);await trace("preview");
        if (!document.querySelector('#divider')) throw Error('missing divider');
        await document.querySelector('#prepareClip').onclick();
        const players=Array.from(document.querySelectorAll('.compare video'));
        if(players.length!==2||players.some(p=>p.error||p.readyState<1))throw Error('video preview failed');
        await trace('video-clips-ok');
        document.querySelector('#sampleProfile').value='discord';
        await document.querySelector('#addProfile').onclick();
        await trace('profiles='+document.querySelectorAll('.sampleCard').length);
        if(document.querySelectorAll('.sampleCard').length!==2 || document.querySelector('#sideA').value!=='1')return;
        const keep=options();
        document.querySelectorAll('.useProfile')[1].click();
        if(options().target!==20||!options().transform.decimal)return;
        await reviewBatch();
        if(!document.querySelector('#confirmBatch')||document.querySelectorAll('.impactRow').length!==2)return;
        await trace('comparison-and-budget-ok');
        document.querySelector('#panel').close();
        applySettings(keep);
        document.querySelector('#preset').value='';
        await start();await trace("converted");
        const valid=selected().every((r,i)=>expected[i]?r.state.textContent.includes('−'):r.state.textContent.includes('insuffisant')||r.state.textContent.includes('Gain estimé'));
        const root=scanned;
        await scan([root,root+'/Portrait'],false);
        if(catalog.length!==3||!document.querySelector('#watch').disabled)throw Error('mixed folders or deduplication');
        const space=await window.__TAURI__.core.invoke('storage',{{ids:selected().map(r=>r.video.id),options:options(),output:null}});
        if(space.length!==1||space[0].free<=0)throw Error('volume preflight');
        await trace('multi-source-and-volume-ok');
        await scan([root+'/input.mkv'],true);
        applySettings(presetOptions('convert'));
        document.querySelector('#engine').value='cpu';
        document.querySelector('#quality').value='30';
        const check=document.querySelector('#replaceOriginals');
        if(check.checked||check.disabled)throw Error('replacement enabled by default');
        check.click();
        await reviewBatch();
        if(!document.querySelector('#confirmBatch')||!document.querySelector('#details').textContent.includes('Originals'))throw Error('missing replacement review');
        await document.querySelector('#confirmBatch').onclick();
        const latest=sessions[0].replacements[0];
        if(!latest||check.checked||!document.querySelector('#start').disabled)throw Error('replacement failed');
        await trace('replace-mkv-mp4-ok');
        const slot=latest.backup.slice(0,Math.max(latest.backup.lastIndexOf('/'),latest.backup.lastIndexOf(String.fromCharCode(92))));
        const local=await window.__TAURI__.core.invoke('recover_backup',{{slot}});
        if(fileKey(local.source)!==fileKey(latest.source)||fileKey(local.target)!==fileKey(latest.target))throw Error('recovery path mismatch');
        if(local.original_sha256!==latest.original_sha256||local.encoded_sha256!==latest.encoded_sha256)throw Error('recovery digest mismatch');
        await trace('recovery-ok');
        if(!sessions[0].spaceBefore[0].free||!sessions[0].spaceAfter[0].free)throw Error('volume history');
        await backupManager();
        const pick=document.querySelector('.backupPick');
        if(!pick||pick.checked||pick.disabled)throw Error('backup inventory');
        pick.click();
        document.querySelector('#restoreBatch').click();
        await document.querySelector('#confirmBackup').onclick();
        await trace('batch-manager-ok');
        if(!latest.restored||!latest.restored.includes('Conversions'))throw Error('restore failed');
        await trace('undo-replacement-ok');
        if(valid)await window.__TAURI__.core.invoke('report_test',{{step:'expected='+((+expected[0])+2*(+expected[1]))}});
        }}catch(e){{ await trace(String(e)) }}
    }})()"#,
        serde_json::json!(path.join("input.mkv")),
        serde_json::json!(path)
    );
    let builder = builder
        .on_page_load(move |view, payload| {
            if payload.event() == PageLoadEvent::Finished {
                view.eval(&script).unwrap();
            }
        })
        .setup(move |app| {
            let handle = app.app_handle().clone();
            std::thread::spawn(move || {
                for _ in 0..1000 {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                    let expected = EXPECTED.load(SeqCst);
                    if expected != 0 {
                        let first = path
                            .join(format!(
                                "_FrameTuck/input.mkv.h264.{mode}.smart93.q24.0.mkv"
                            ))
                            .is_file();
                        let second = path
                            .join(format!(
                                "_FrameTuck/Portrait/vidéo.mkv.h264.{mode}.smart93.q24.0.mkv"
                            ))
                            .is_file();
                        let matches = u8::from(first) + 2 * u8::from(second) == expected
                            && path.join("input.mkv").is_file()
                            && !path.join("input.mp4").exists();
                        let cleaned = fixture.close().is_ok();
                        handle.exit(if matches && cleaned { 0 } else { 3 });
                        return;
                    }
                }
                drop(fixture);
                handle.exit(2)
            });
            Ok(())
        });
    (builder, context)
}
