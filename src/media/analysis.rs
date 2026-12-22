use super::*;
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout};

#[derive(Default)]
struct State {
    enabled: bool,
    disabled: bool,
    session: Option<Session>,
    samples: usize,
    starts: usize,
    failures: usize,
}
thread_local! {static LOCAL:RefCell<State>=RefCell::new(State::default());}
// Workers are scoped to a single batch. Never retain a driver context on a
// long-lived GUI thread or share it between concurrent conversions.
pub(crate) fn begin() {
    LOCAL.with(|s| {
        *s.borrow_mut() = State {
            enabled: true,
            ..State::default()
        }
    })
}
pub(crate) fn counts() -> Value {
    LOCAL.with(|s|{
 let mut s=s.borrow_mut();
 json!({"loopbackSamples":std::mem::take(&mut s.samples),"cudaSessions":std::mem::take(&mut s.starts),"fallbacks":std::mem::take(&mut s.failures)})
 })
}
struct Session {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    dimensions: (u64, u64),
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Session {
    fn start(dimensions: (u64, u64)) -> Result<Self> {
        let exe = vmaf::helper().ok_or("Module absent")?;
        let mut child = cmd(&exe.to_string_lossy())
            .args([dimensions.0.to_string(), dimensions.1.to_string()])
            .args(["3", "--session"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        Ok(Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            dimensions,
        })
    }
    fn score(&mut self, c: &mut Command, stop: &dyn Fn() -> bool) -> Result<f64> {
        let mut ff = c
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(err)?;
        let raw = ff.stdout.take().unwrap();
        let start = Instant::now();
        let size = (self.dimensions.0 * self.dimensions.1 * 2) as usize;
        let result = thread::scope(|scope| {
            let input = &mut self.input;
            let output = &mut self.output;
            let io = scope.spawn(move || exchange(raw, input, output, size));
            while !io.is_finished() {
                if stop() || start.elapsed() > Duration::from_secs(30) {
                    let _ = ff.kill();
                    let _ = self.child.kill();
                    break;
                }
                thread::sleep(Duration::from_millis(5));
            }
            io.join().map_err(|_| "CUDA pipe".to_string())?
        });
        if result.is_err() {
            let _ = ff.kill();
        }
        let status = ff.wait().map_err(err)?;
        if !status.success() || stop() {
            return Err("Analyse interrompue".into());
        }
        result
    }
}
fn exchange(
    mut raw: impl Read,
    mut input: impl Write,
    mut output: impl BufRead,
    size: usize,
) -> Result<f64> {
    let mut frame = vec![0; size];
    let mut n = 0usize;
    input.write_all(b"S").map_err(err)?;
    while raw.read(&mut frame[..1]).map_err(err)? != 0 {
        n += 1;
        if n > 48 {
            return Err("Extrait trop long".into());
        }
        raw.read_exact(&mut frame[1..]).map_err(err)?;
        input.write_all(&[1]).map_err(err)?;
        input.write_all(&frame).map_err(err)?;
    }
    if n == 0 {
        return Err("Extrait vide".into());
    }
    input.write_all(&[0]).map_err(err)?;
    input.flush().map_err(err)?;
    let mut line = String::new();
    output.read_line(&mut line).map_err(err)?;
    let mut fields = line.split_whitespace();
    if fields.next() != Some("CUDA")
        || fields.next().and_then(|v| v.parse::<usize>().ok()) != Some(n)
    {
        return Err("Nombre d’images CUDA invalide".into());
    }
    fields
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| (0.0..=100.0).contains(v))
        .ok_or_else(|| "Score CUDA invalide".into())
}
fn loopback(base: &Command, path: &Path, reference: &str, cuda: bool) -> Command {
    // Decode packets directly from output 0. Pair by decoded presentation order
    // and keep both neighbours of every sixth frame for temporal features.
    let graph = if cuda {
        format!(
            "[0:v:0]{reference},trim=end_frame=48,settb=1/1000,setpts=N*40,extractplanes=y[r];[dec:0]settb=1/1000,setpts=N*40,extractplanes=y[d];[r][d]vstack=shortest=1,select='lte(mod(n+1,6),2)'[pair]"
        )
    } else {
        format!(
            "[0:v:0]{reference},trim=end_frame=48,settb=1/1000,setpts=N*40[r];[dec:0]settb=1/1000,setpts=N*40[d];[d][r]libvmaf=shortest=1:n_threads=2:n_subsample=6:log_fmt=json:log_path=score.json[pair]"
        )
    };
    let mut c = tool("ffmpeg");
    c.args(base.get_args()).arg(path).args([
        "-threads",
        "2",
        "-dec",
        "0:0",
        "-filter_complex_threads",
        "2",
        "-filter_complex",
        &graph,
        "-map",
        "[pair]",
        "-an",
        "-fps_mode",
        "passthrough",
        "-enc_time_base",
        "1:1000",
        "-threads",
        "1",
        "-f",
        if cuda { "rawvideo" } else { "null" },
        "-",
    ]);
    c
}
impl State {
    fn attempt(
        &mut self,
        base: &Command,
        g: &transform::Geometry,
        path: &Path,
        cuda: bool,
        stop: &dyn Fn() -> bool,
    ) -> Option<f64> {
        let reference = if g.filters.is_empty() {
            "null"
        } else {
            &g.filters
        };
        let mut c = loopback(base, path, reference, cuda);
        if !cuda {
            let temp = tempfile::tempdir().ok()?;
            c.current_dir(temp.path());
            run(&mut c, stop, true).ok()?;
            return vmaf::read_score(temp.path()).ok();
        }
        let dims = (g.w, g.h);
        if self.session.as_ref().is_none_or(|s| s.dimensions != dims) {
            self.session = None;
            self.starts += 1;
            self.session = Session::start(dims).ok();
        }
        self.session.as_mut()?.score(&mut c, stop).ok()
    }
}
pub(super) fn sample(
    base: &Command,
    v: &Video,
    o: &Options,
    path: &Path,
    stop: &dyn Fn() -> bool,
) -> Option<(f64, &'static str)> {
    if o.transform.min_vmaf == 0 || stop() || !v.path.is_absolute() || !path.is_absolute() {
        return None;
    }
    let g = o.geometry(v);
    let cuda = o.transform.vmaf_device != "cpu" && vmaf::available() && !v.picture.ten_bit;
    if !cuda && o.transform.vmaf_device == "cuda" {
        return None;
    }
    if cuda
        && (!(16..=4096).contains(&g.w)
            || !(16..=4096).contains(&g.h)
            || !g.w.is_multiple_of(2)
            || !g.h.is_multiple_of(2))
    {
        return None;
    }
    LOCAL.with(|slot| {
        let mut state = slot.borrow_mut();
        if !state.enabled || state.disabled {
            return None;
        }
        if let Some(score) = state.attempt(base, &g, path, cuda, stop) {
            state.samples += 1;
            Some((score, if cuda { "CUDA" } else { "CPU" }))
        } else {
            state.session = None;
            state.disabled = true;
            state.failures += 1;
            None
        }
    })
}
#[test]
fn rejects_partial_or_mismatched_frames() {
    let check = |bytes: &[u8], reply: &[u8]| exchange(bytes, Vec::new(), reply, 4);
    assert_eq!(check(&[0; 8], b"CUDA 2 96.5").unwrap(), 96.5);
    assert!(check(&[0; 7], b"CUDA 2 96.5").is_err());
    assert!(check(&[0; 8], b"CUDA 1 98").is_err());
    assert!(check(&[0; 8], b"CUDA 2 NaN").is_err());
}
