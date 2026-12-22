use super::*;
use rusqlite::Connection;
fn store(db: &mut Connection, revision: i64, payload: Option<String>) -> Result<Value> {
    db.busy_timeout(std::time::Duration::from_secs(3))
        .map_err(err)?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    tx.execute_batch("CREATE TABLE IF NOT EXISTS queue(id INTEGER PRIMARY KEY, rev INTEGER NOT NULL, data TEXT NOT NULL);").map_err(err)?;
    if let Some(data) = payload {
        let _: Vec<Value> = serde_json::from_str(&data).map_err(err)?;
        let changed = if revision == 0 {
            tx.execute("INSERT OR IGNORE INTO queue VALUES(1,1,?1)", [data])
        } else {
            tx.execute(
                "UPDATE queue SET rev=rev+1,data=?1 WHERE id=1 AND rev=?2",
                rusqlite::params![data, revision],
            )
        }
        .map_err(err)?;
        if changed != 1 {
            return Err("Conflit de file".into());
        }
        tx.commit().map_err(err)?;
        return Ok(json!({"revision":revision+1}));
    }
    use rusqlite::OptionalExtension;
    let row = tx
        .query_row("SELECT rev,data FROM queue WHERE id=1", [], |row| {
            Ok(json!({"revision":row.get::<_,i64>(0)?,"data":row.get::<_,String>(1)?}))
        })
        .optional()
        .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(row.unwrap_or_else(|| json!({"revision":0})))
}
#[tauri::command]
pub async fn queue_snapshot(revision: i64, payload: Option<String>) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = profiles::config()?;
        std::fs::create_dir_all(&root).map_err(err)?;
        let mut db = Connection::open(root.join("queue.sqlite3")).map_err(err)?;
        store(&mut db, revision, payload)
    })
    .await
    .map_err(err)?
}
#[test]
fn prevents_stale_writes() {
    let mut db = Connection::open_in_memory().unwrap();
    assert_eq!(store(&mut db, 0, None).unwrap()["revision"], 0);
    store(&mut db, 0, Some("[1]".into())).unwrap();
    assert!(store(&mut db, 0, Some("[]".into())).is_err());
    assert_eq!(store(&mut db, 0, None).unwrap()["data"], "[1]");
    assert!(store(&mut db, 1, Some("bad".into())).is_err());
    store(&mut db, 1, Some("[]".into())).unwrap();
}
#[tauri::command]
pub async fn review_files(ids: Vec<usize>) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        use sha2::{Digest, Sha256};
        use std::collections::HashMap;
        let _job = Job::begin()?;
        let lib = LIBRARY.lock().map_err(err)?;
        let videos = &lib.as_ref().ok_or("Analyse requise")?.videos;
        let mut sizes = HashMap::new();
        for &i in &ids {
            let v = videos.get(i).ok_or("Fichier absent")?;
            *sizes.entry(v.size).or_insert(0usize) += 1;
        }
        let mut seen = HashMap::new();
        let mut result = vec![];
        for i in ids {
            if stopped() {
                return Err("Arrêté".into());
            }
            let v = &videos[i];
            let mut reason = "";
            if sizes[&v.size] > 1 {
                use std::io::Read;
                let mut file = std::fs::File::open(&v.path).map_err(err)?;
                let mut hash = Sha256::new();
                let mut chunk = vec![0u8; 262144];
                loop {
                    if stopped() {
                        return Err("Arrêté".into());
                    }
                    let n = file.read(&mut chunk).map_err(err)?;
                    if n == 0 {
                        break;
                    }
                    hash.update(&chunk[..n]);
                }
                let key = hash.finalize();
                if seen.insert(key, i).is_some() {
                    reason = "Doublon exact";
                }
            }
            if reason.is_empty()
                && matches!(v.codec.as_str(), "hevc" | "av1" | "vp9")
                && v.seconds > 0.
                && v.fps > 0.
                && v.size as f64 * 8. / (v.w as f64 * v.h as f64 * v.seconds * v.fps) < 0.045
            {
                reason = "Déjà compact";
            }
            if !reason.is_empty() {
                result.push(json!({"id":i,"reason":reason}));
            }
        }
        Ok(json!(result))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
pub fn activity() -> Value {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Input {
            size: u32,
            time: u32,
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetLastInputInfo(p: *mut Input) -> i32;
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetTickCount() -> u32;
        }
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn SHQueryUserNotificationState(p: *mut i32) -> i32;
        }
        let mut last = Input { size: 8, time: 0 };
        let mut state = 0;
        // Both Win32 APIs synchronously fill caller-owned scalar structures.
        unsafe {
            let active =
                GetLastInputInfo(&mut last) != 0 && GetTickCount().wrapping_sub(last.time) < 30000;
            let fullscreen =
                SHQueryUserNotificationState(&mut state) == 0 && matches!(state, 3 | 4);
            json!({"active":active,"fullscreen":fullscreen})
        }
    }
    #[cfg(not(windows))]
    {
        json!({})
    }
}

static OUTPUTS: Mutex<Vec<(usize, PathBuf, PathBuf)>> = Mutex::new(Vec::new());
pub fn reset() {
    if let Ok(mut outputs) = OUTPUTS.lock() {
        outputs.clear()
    }
}
pub fn remember(event: &Value, lib: &Library) {
    if let Some(id) = event["id"].as_u64()
        && let Some(src) = lib.videos.get(id as usize)
        && event["result"]["state"] == "Terminé"
        && event["result"]["replacement"].is_null()
        && let Some(out) = event["result"]["output"].as_str()
        && let Ok(mut outputs) = OUTPUTS.lock()
    {
        outputs.push((id as usize, src.path.clone(), PathBuf::from(out)))
    }
}
#[tauri::command]
pub async fn compare_copy(index: usize, fraction: f64) -> Result<Value> {
    let (_, src, out) = OUTPUTS
        .lock()
        .map_err(err)?
        .iter()
        .find(|r| r.0 == index)
        .cloned()
        .ok_or("Copie indisponible")?;
    tauri::async_runtime::spawn_blocking(move || {
        let a = probe(&src, &|| false)?;
        let b = probe(&out, &|| false)?;
        let t = a.seconds.min(b.seconds) * fraction.clamp(0., 0.95);
        Ok(json!({"before":poster(&a,t)?,"after":poster(&b,t)?,"time":t}))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
pub fn pressure(high: bool) {
    if !high || matches!(STATUS.load(SeqCst), 1 | 3) {
        batch::set_pressure(high);
    }
}
fn cpu_load() -> Option<f64> {
    static LAST: Mutex<Option<(u64, u64)>> = Mutex::new(None);
    let (i, t) = system::cpu_ticks()?;
    let (a, b) = LAST.lock().ok()?.replace((i, t))?;
    let total = t.checked_sub(b)?;
    if total == 0 {
        return None;
    }
    Some((100. - 100. * i.checked_sub(a)? as f64 / total as f64).clamp(0., 100.))
}
fn sensors(text: &str, cpu: Option<f64>) -> Value {
    let mut cards = Vec::new();
    for line in text.lines() {
        let fields: Vec<_> = line.split(',').map(str::trim).collect();
        if fields.len() != 6 {
            continue;
        }
        let value = |i: usize| {
            fields[i]
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.)
        };
        cards.push(json!({"id":fields[0],"temp":value(1),"watts":value(2),"gpu":value(3),"encoder":value(4),"decoder":value(5)}));
    }
    json!({"cpu":cpu,"soc":system::soc_temperature(),"cards":cards})
}
#[test]
fn missing_readings_stay_unknown() {
    let v = sensors("0, 55.8, N/A, 77, 12, 35\n1, 44, 71.2, 0, 0, N/A", None);
    assert!(v["cards"][0]["watts"].is_null());
    assert_eq!(v["cards"][1]["watts"], 71.2);
    assert_eq!(v["cards"][0]["decoder"], 35.0);
    assert!(v["cards"][1]["decoder"].is_null());
    assert!(v["cpu"].is_null());
}
#[tauri::command]
pub async fn gpu_temperature() -> Result<Value> {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        let path = "C:/Windows/System32/nvidia-smi.exe";
        #[cfg(not(windows))]
        let path = "/usr/bin/nvidia-smi";
        let data = cmd(path)
            .args([
                "--query-gpu=index,temperature.gpu,power.draw,utilization.gpu,utilization.encoder,utilization.decoder",
                "--format=csv,noheader,nounits",
            ])
            .output()
            .ok()
            .filter(|p| p.status.success());
        let raw = data
            .as_ref()
            .map(|p| String::from_utf8_lossy(&p.stdout))
            .unwrap_or_default();
        Ok(sensors(&raw, cpu_load()))
    })
    .await
    .map_err(err)?
}
