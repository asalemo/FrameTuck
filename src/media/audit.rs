use super::*;
use std::collections::BTreeMap;

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug)]
pub(super) struct Metadata {
    chapters: Vec<(f64, f64, String)>,
    tags: BTreeMap<String, String>,
}

impl Metadata {
    pub fn from_probe(data: &Value) -> Self {
        let mut tags = BTreeMap::new();
        let mut collect = |prefix: &str, values: &Value| {
            if let Some(fields) = values.as_object() {
                for (key, value) in fields {
                    let key = key.to_lowercase();
                    // Exclude technical, per-muxer fields and track language, which
                    // is reported separately. Values never enter the exported report.
                    if matches!(
                        key.as_str(),
                        "encoder"
                            | "major_brand"
                            | "minor_version"
                            | "compatible_brands"
                            | "duration"
                            | "language"
                            | "handler_name"
                            | "vendor_id"
                            | "bps"
                            | "number_of_bytes"
                            | "number_of_frames"
                    ) || key.starts_with("_statistics_")
                    {
                        continue;
                    }
                    if let Some(value) = value.as_str() {
                        tags.insert(format!("{prefix}{key}"), value.to_owned());
                    }
                }
            }
        };
        collect("", &data["format"]["tags"]);
        let mut counts = BTreeMap::new();
        for stream in data["streams"].as_array().into_iter().flatten() {
            let kind = stream["codec_type"].as_str().unwrap_or("?");
            let n = counts.entry(kind).or_insert(0);
            *n += 1;
            collect(&format!("{kind} #{n} · "), &stream["tags"]);
        }
        let chapters = data["chapters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                (
                    c["start_time"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or_default(),
                    c["end_time"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or_default(),
                    c["tags"]["title"].as_str().unwrap_or_default().into(),
                )
            })
            .collect();
        Self { chapters, tags }
    }
}
impl Options {
    pub(super) fn audit(&self, v: &Video, out: Option<&Video>) -> Value {
        let expected = self.streams(v);
        let mut changes = Vec::new();
        let mut positions = BTreeMap::new();
        let mut incompatible = false;
        for t in &v.tracks {
            let next = expected.iter().find(|k| k.index == t.index);
            let actual = if let (Some(output), Some(_)) = (out, next) {
                let n = positions.entry(&t.kind).or_insert(0);
                let found = output
                    .tracks
                    .iter()
                    .filter(|item| item.kind == t.kind)
                    .nth(*n);
                *n += 1;
                found
            } else {
                next
            };
            let action = match actual {
                None => "removed",
                Some(item)
                    if matches!(self.format.as_str(), "mp4" | "mov" | "webm")
                        && t.kind == "subtitle"
                        && !item.text() =>
                {
                    incompatible = true;
                    "blocked"
                }
                Some(item)
                    if t.kind == "audio" && self.tracks.recode()
                        || t.codec != item.codec
                        || t.channels != item.channels
                        || t.language != item.language
                        || t.forced != item.forced =>
                {
                    "changed"
                }
                _ => "kept",
            };
            changes.push(json!({"before":t,"after":actual,"action":action}));
        }
        let tags=v.metadata.tags.iter().filter_map(|(name,val)|{
            match out {
                Some(after) if after.metadata.tags.get(name)==Some(val)=>None,
                Some(after)=>Some(json!({"name":name,"action":if after.metadata.tags.contains_key(name){"changed"}else{"removed"}})),
                None=>Some(json!({"name":name,"action":"check"}))
            }
        }).collect::<Vec<_>>();
        let chapters: Vec<_> = v
            .metadata
            .chapters
            .iter()
            .enumerate()
            .map(|(i, (at, end, title))| {
                let action = match out {
                    None => "check",
                    Some(after) => match after.metadata.chapters.get(i) {
                        None => "removed",
                        Some((start, finish, label))
                            if (start - at).abs() > 0.05
                                || (finish - end).abs() > 0.05
                                || label != title =>
                        {
                            "changed"
                        }
                        _ => "kept",
                    },
                };
                json!({"i":i+1,"title":title,"at":at,"end":end,"action":action})
            })
            .collect();
        let risk = incompatible
            || changes.iter().any(|c| c["action"] != "kept")
            || !tags.is_empty()
            || chapters.iter().any(|c| c["action"] != "kept");
        json!({"tracks":changes,"tags":tags,"chapters":chapters,"risk":risk,"blocked":incompatible})
    }
}
