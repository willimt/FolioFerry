use super::{Entry, EntrySource};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

// A local snapshot keeps both members together across imports and restarts.
pub(super) const MAGIC: &[u8] = b"FolioFerry SumatraDict v1\0";
pub(super) const LIMIT: usize = 96 * 1024 * 1024;

fn invalid() -> String {
    crate::tr_format!(
        "Sumatra 词典格式无效或文件不配对。",
        "Invalid or mismatched Sumatra dictionary files."
    )
}

pub(super) fn snapshot(source: &Path) -> Result<Vec<u8>, String> {
    let pairs: Vec<PathBuf> = if source.is_dir() {
        ["SumatraDict", "SumatraDictZh"]
            .iter()
            .map(|name| source.join(name))
            .filter(|base| {
                base.with_extension("idx").exists() || base.with_extension("dat").exists()
            })
            .collect()
    } else {
        if source
            .file_stem()
            .is_some_and(|s| s.eq_ignore_ascii_case("SumatraDictAudio"))
        {
            return Err(crate::tr_format!(
                "请选择文字词典的 .idx 或 .dat 文件。",
                "Choose a text dictionary .idx or .dat file."
            ));
        }
        vec![source.to_owned()]
    };
    if pairs.is_empty() {
        return Err(crate::tr_format!(
            "目录中未找到内置文字词典。",
            "No text dictionary was found in this folder."
        ));
    }
    let mut out = MAGIC.to_vec();
    for base in pairs {
        for ext in ["idx", "dat"] {
            let path = base.with_extension(ext);
            let file = File::open(&path).map_err(|e| {
                crate::tr_format!(
                    "无法打开配对文件 {}：{e}",
                    "Could not open paired file {}: {e}",
                    path.display()
                )
            })?;
            let start = out.len();
            let room = LIMIT.saturating_sub(start + 4);
            out.extend_from_slice(&[0; 4]);
            let size = file
                .take(room as u64 + 1)
                .read_to_end(&mut out)
                .map_err(|e| e.to_string())?;
            if size > room {
                return Err(crate::tr_format!(
                    "文字词库超过 96 MiB。",
                    "The text dictionaries exceed 96 MiB."
                ));
            }
            out[start..start + 4].copy_from_slice(&(size as u32).to_le_bytes());
        }
    }
    Ok(out)
}

fn member<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let (data, rest) = bytes[4..].split_at_checked(len)?;
    *bytes = rest;
    Some(data)
}

fn read_record<'a>(
    record: &'a [u8],
    mut sense: impl FnMut(&str, &str, &str),
    mut example: impl FnMut(&str, &str),
) -> Option<(&'a str, &'a str)> {
    let mut lines = std::str::from_utf8(record).ok()?.lines();
    if lines.next()? != "SDICT1" {
        return None;
    }
    let headword = lines.next()?.trim();
    let phonetic = lines.next()?;
    let groups = lines.next()?.parse::<usize>().ok()?;
    let mut has_definition = false;
    for _ in 0..groups {
        let label = lines.next()?;
        let category = lines.next()?;
        let prefix = if label.is_empty() { category } else { label };
        let count = lines.next()?.parse::<usize>().ok()?;
        for _ in 0..count {
            let line = lines.next()?;
            let (original, translation) = line.split_once('\t').unwrap_or((line, ""));
            let (original, translation) = (original.trim(), translation.trim());
            if !original.is_empty() || !translation.is_empty() {
                sense(
                    if prefix == phonetic { "" } else { prefix },
                    original,
                    translation,
                );
                has_definition = true;
            }
        }
        let original = lines.next()?;
        let translation = lines.next()?;
        if !original.is_empty() || !translation.is_empty() {
            example(original, translation);
            has_definition = true;
        }
    }
    (has_definition && !headword.is_empty() && lines.all(|line| line.is_empty()))
        .then_some((headword, phonetic))
}

fn entry(record: &[u8], source: EntrySource) -> Option<Entry> {
    let mut senses = Vec::new();
    let mut examples = Vec::new();
    let (headword, phonetic) = read_record(
        record,
        |prefix, original, translation| {
            let gloss = match (original.is_empty(), translation.is_empty()) {
                (_, true) => original.to_owned(),
                (true, false) => translation.to_owned(),
                _ => format!("{translation} ({original})"),
            };
            senses.push(if prefix.is_empty() {
                gloss
            } else {
                format!("{prefix} {gloss}")
            });
        },
        |original, translation| {
            examples.push(format!("{original} {translation}").trim().to_owned())
        },
    )?;
    senses.extend(examples);
    Some(Entry {
        headword: headword.into(),
        phonetic: phonetic.into(),
        definition: senses.join("\n").replace("\\n", "\n").replace("\\\\", "\\"),
        source,
    })
}

pub(super) fn key(text: &str) -> String {
    let mut tokens = text.split_whitespace();
    let first = tokens.next().unwrap_or("");
    let Some(second) = tokens.next() else {
        return first.to_lowercase();
    };
    let mut normalized = String::with_capacity(text.len());
    normalized.push_str(first);
    for token in std::iter::once(second).chain(tokens) {
        normalized.push(' ');
        normalized.push_str(token);
    }
    normalized.to_lowercase()
}

// Every alias points into the same validated UTF-8 data. Format senses and examples
// for the requested record on lookup instead of retaining strings for every entry.
pub(crate) struct Index {
    data: Box<[u8]>,
    ranges: HashMap<Box<str>, (u32, u32)>,
    source: EntrySource,
}

impl Index {
    pub(super) fn len(&self) -> usize {
        self.ranges.len()
    }

    pub(super) fn lookup(&self, key: &str) -> Option<Entry> {
        let &(start, end) = self.ranges.get(key)?;
        entry(&self.data[start as usize..end as usize], self.source)
    }

    pub(super) fn parse(bytes: &[u8], source: EntrySource) -> Result<Self, String> {
        if bytes.len() > LIMIT {
            return Err(invalid());
        }
        let mut input = bytes.strip_prefix(MAGIC).ok_or_else(invalid)?;
        let mut data = Vec::with_capacity(bytes.len());
        let mut ranges = HashMap::new();
        while !input.is_empty() {
            let index = std::str::from_utf8(member(&mut input).ok_or_else(invalid)?)
                .map_err(|_| invalid())?;
            let member_data = member(&mut input).ok_or_else(invalid)?;
            let mut lines = index.lines();
            if !matches!(
                lines.next(),
                Some("# SumatraDict idx v1" | "# SumatraDictZh idx v1")
            ) {
                return Err(invalid());
            }
            let mut seen = HashSet::new();
            for (line_no, line) in lines.enumerate() {
                let mut fields = line.split('\t');
                let alias = fields.next().unwrap_or("").trim();
                let offset = fields
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or_else(invalid)?;
                let length = fields
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or_else(invalid)?;
                let end = offset.checked_add(length).ok_or_else(invalid)?;
                let record = member_data.get(offset..end).ok_or_else(invalid)?;
                if alias.is_empty() {
                    return Err(invalid());
                }
                // LIMIT bounds every absolute offset to u32.
                let range = ((data.len() + offset) as u32, (data.len() + end) as u32);
                if seen.insert(range) {
                    let (headword, _) =
                        read_record(record, |_, _, _| {}, |_, _| {}).ok_or_else(|| {
                            crate::tr_format!(
                                "索引第 {} 行的释义无效。",
                                "Invalid definition at index line {}.",
                                line_no + 2
                            )
                        })?;
                    ranges.insert(key(headword).into_boxed_str(), range);
                    if headword == alias {
                        continue;
                    }
                }
                ranges.entry(key(alias).into_boxed_str()).or_insert(range);
            }
            if seen.is_empty() {
                return Err(invalid());
            }
            data.extend_from_slice(member_data);
        }
        if ranges.is_empty() {
            return Err(invalid());
        }
        Ok(Self {
            data: data.into_boxed_slice(),
            ranges,
            source,
        })
    }
}
