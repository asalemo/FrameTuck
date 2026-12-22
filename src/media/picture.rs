//! Source/display geometry and colour information that must survive a conversion.
use super::*;

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, Default, PartialEq)]
pub(super) struct Picture {
    pub rotation: i64,
    pub ten_bit: bool,
    pub transfer: String,
    primaries: String,
    matrix: String,
    range: String,
    mastering: Option<String>,
    light: Option<(u64, u64)>,
}

fn scaled(data: &Value, key: &str, scale: u64) -> Result<u64> {
    let bad = "Métadonnées HDR invalides";
    let (a, b) = data[key]
        .as_str()
        .and_then(|s| s.split_once('/'))
        .ok_or(bad)?;
    let n = a
        .parse::<u64>()
        .map_err(err)?
        .checked_mul(scale)
        .ok_or(bad)?;
    let d = b.parse::<u64>().map_err(err)?;
    if d == 0 || n % d != 0 || n / d > u32::MAX as u64 {
        return Err(bad.into());
    }
    Ok(n / d)
}

impl Picture {
    pub fn read(stream: &Value, path: &Path, stop: &dyn Fn() -> bool) -> Result<Self> {
        let field = |key: &str| {
            stream[key]
                .as_str()
                .filter(|v| *v != "unknown" && *v != "unspecified")
                .unwrap_or("")
                .to_owned()
        };
        let mut p = Self {
            ten_bit: stream["pix_fmt"] == "yuv420p10le",
            transfer: field("color_transfer"),
            matrix: field("color_space"),
            primaries: field("color_primaries"),
            range: field("color_range"),
            ..Default::default()
        };
        if !matches!(
            stream["field_order"].as_str(),
            None | Some("unknown" | "progressive")
        ) {
            return Err("Vidéo entrelacée".into());
        }
        if !p.ten_bit && stream["pix_fmt"] != "yuv420p" {
            return Err("Format vidéo hors 4:2:0 8 ou 10 bits".into());
        }

        for item in stream["side_data_list"].as_array().into_iter().flatten() {
            if item["side_data_type"] == "Display Matrix" || item.get("rotation").is_some() {
                let angle = item["rotation"].as_i64().ok_or("Rotation incompatible")?;
                if angle % 90 != 0 {
                    return Err("Rotation incompatible".into());
                }
                if let Some(matrix) = item["displaymatrix"].as_str() {
                    let m: Vec<i64> = matrix
                        .lines()
                        .filter_map(|s| s.split_once(':'))
                        .flat_map(|(_, values)| values.split_whitespace())
                        .filter_map(|s| s.parse().ok())
                        .collect();
                    if m.len() != 9
                        || ![m[0], m[1], m[3], m[4]]
                            .iter()
                            .all(|n| matches!(n, -65536 | 0 | 65536))
                        || m[0] * m[4] - m[1] * m[3] != 1 << 32
                    {
                        return Err("Rotation incompatible".into());
                    }
                }
                p.rotation = angle.rem_euclid(360);
            }
            p.read_side(item)?;
        }
        if p.ten_bit {
            let raw = run(
                tool("ffprobe")
                    .args([
                        "-v",
                        "error",
                        "-protocol_whitelist",
                        "file,pipe",
                        "-select_streams",
                        "v:0",
                        "-read_intervals",
                        "%+#6",
                        "-show_frames",
                        "-show_entries",
                        "frame=side_data_list,color_primaries,color_transfer,color_space,color_range",
                        "-of",
                        "json",
                    ])
                    .arg(path),
                stop,
                true,
            )?;
            let data: Value = serde_json::from_str(&raw).map_err(err)?;
            let frames = data["frames"]
                .as_array()
                .filter(|a| !a.is_empty())
                .ok_or("Image 10 bits illisible")?;
            for frame in frames {
                // Some containers omit the VUI. Read the tags signaled by decoded pictures as well.
                for (key, current) in [
                    ("color_transfer", &mut p.transfer),
                    ("color_primaries", &mut p.primaries),
                    ("color_space", &mut p.matrix),
                    ("color_range", &mut p.range),
                ] {
                    if let Some(value) = frame[key]
                        .as_str()
                        .filter(|s| *s != "unknown" && *s != "unspecified")
                    {
                        if !current.is_empty() && current != value {
                            return Err("Métadonnées HDR contradictoires".into());
                        }
                        *current = value.into();
                    }
                }
                for item in frame["side_data_list"].as_array().into_iter().flatten() {
                    p.read_side(item)?;
                }
            }
        }
        if (p.mastering.is_some() || p.light.is_some()) && !p.hdr() {
            return Err("Métadonnées HDR incomplètes".into());
        }
        if p.hdr() && (!p.ten_bit || p.primaries != "bt2020" || p.matrix != "bt2020nc") {
            return Err("HDR incompatible · BT.2020 10 bits requis".into());
        }
        Ok(p)
    }
    fn read_side(&mut self, data: &Value) -> Result<()> {
        let kind = data["side_data_type"].as_str().unwrap_or("");
        if [
            "DOVI",
            "Dolby Vision",
            "HDR10+",
            "HDR Dynamic",
            "2094-40",
            "HDR Vivid",
        ]
        .iter()
        .any(|key| kind.contains(key))
        {
            return Err("HDR dynamique non pris en charge".into());
        }
        match kind {
            "Mastering display metadata" => {
                let xy = |name| scaled(data, name, 50000);
                let value = format!(
                    "G({},{})B({},{})R({},{})WP({},{})L({},{})",
                    xy("green_x")?,
                    xy("green_y")?,
                    xy("blue_x")?,
                    xy("blue_y")?,
                    xy("red_x")?,
                    xy("red_y")?,
                    xy("white_point_x")?,
                    xy("white_point_y")?,
                    scaled(data, "max_luminance", 10000)?,
                    scaled(data, "min_luminance", 10000)?
                );
                if self.mastering.as_ref().is_some_and(|s| s != &value) {
                    return Err("HDR dynamique non pris en charge".into());
                }
                self.mastering = Some(value);
            }
            "Content light level metadata" => {
                let read = |key: &str| {
                    data[key]
                        .as_u64()
                        .filter(|n| *n <= 65535)
                        .ok_or("Métadonnées HDR invalides")
                };
                let value = (read("max_content")?, read("max_average")?);
                if self.light.is_some_and(|s| s != value) {
                    return Err("HDR dynamique non pris en charge".into());
                }
                self.light = Some(value);
            }
            _ => {}
        }
        Ok(())
    }
    pub fn hdr(&self) -> bool {
        matches!(self.transfer.as_str(), "smpte2084" | "arib-std-b67")
    }
    pub fn preview(&self, filter: &str) -> String {
        if self.hdr() {
            format!(
                "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=mobius:desat=2,zscale=t=bt709:m=bt709:r=tv,format=yuv420p,sidedata=mode=delete:type=MASTERING_DISPLAY_METADATA,sidedata=mode=delete:type=CONTENT_LIGHT_LEVEL,{filter}"
            )
        } else {
            filter.to_string()
        }
    }
    pub fn params(&self) -> String {
        let mut extra = String::new();
        if let Some(m) = &self.mastering {
            extra.push_str(&format!(":master-display={m}"))
        }
        if let Some((n, a)) = self.light {
            extra.push_str(&format!(":max-cll={n},{a}"))
        }
        extra
    }
    pub fn apply(&self, c: &mut Command, mode: &str) {
        if !self.ten_bit {
            return;
        }
        if mode != "vaapi" {
            c.args([
                "-pix_fmt",
                if mode == "cpu" {
                    "yuv420p10le"
                } else {
                    "p010le"
                },
            ]);
        }
        for (flag, value) in [
            ("-color_primaries", &self.primaries),
            ("-colorspace", &self.matrix),
            ("-color_trc", &self.transfer),
            ("-color_range", &self.range),
        ] {
            if !value.is_empty() {
                c.args([flag, value]);
            }
        }
    }
    pub fn preserved(&self, out: &Self, copy: bool) -> bool {
        out.rotation == if copy { self.rotation } else { 0 }
            && self.ten_bit == out.ten_bit
            && (!self.ten_bit
                || ((self.transfer.is_empty() || self.transfer == out.transfer)
                    && (self.matrix.is_empty() || self.matrix == out.matrix)
                    && (self.primaries.is_empty() || self.primaries == out.primaries)
                    && (self.range.is_empty() || self.range == out.range)
                    && (self.mastering.is_none() || self.mastering == out.mastering)
                    && (self.light.is_none() || self.light == out.light)))
    }
}
