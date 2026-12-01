use crate::i18n::tr;
use crate::preferences::{data_dir, write_atomic};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read},
    path::Path,
};

mod general;
pub(crate) use general::{FALLBACK_BYTES, GeneralPack, PACK_BYTES, PACK_WORDS};
const MAX_PACK_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Entry {
    pub headword: String,
    pub definition: String,
    pub phonetic: String,
}

#[derive(Default)]
pub struct Dictionary {
    general: Option<GeneralPack>,
    custom: HashMap<String, Entry>,
}

fn read_pack(file: File) -> Result<String, String> {
    let mut bytes = Vec::new();
    file.take(MAX_PACK_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_PACK_BYTES {
        return Err(tr("词表超过 32 MiB。").into());
    }
    String::from_utf8(bytes).map_err(|_| tr("词表必须采用 UTF-8 编码。").into())
}

fn normalize(word: &str) -> String {
    word.trim()
        .trim_matches(|c: char| !c.is_ascii_alphabetic())
        .replace('’', "'")
        .replace(['‑', '‐'], "-")
        .to_ascii_lowercase()
}

fn parse_pack(input: &str) -> Result<HashMap<String, Entry>, String> {
    let mut entries = HashMap::new();
    for (n, line) in input.trim_start_matches('\u{feff}').lines().enumerate() {
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let mut fields = line.split('\t').map(str::trim);
        let headword = fields.next().unwrap_or("");
        let definition = fields.next().unwrap_or("");
        let phonetic = fields.next().unwrap_or("");
        let key = normalize(headword);
        if key.is_empty()
            || definition.is_empty()
            || fields.next().is_some()
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphabetic() || c == b'-' || c == b'\'')
        {
            return Err(crate::tr_format!(
                "第 {} 行格式错误。每行应为英文单词、中文释义及可选音标，列间用 Tab 分隔。",
                "Invalid entry on line {}. Separate the English word, Chinese definition, and optional pronunciation with tabs.",
                n + 1
            ));
        }
        entries.insert(
            key,
            Entry {
                headword: headword.to_owned(),
                definition: definition.to_owned(),
                phonetic: phonetic.to_owned(),
            },
        );
    }
    if entries.is_empty() {
        return Err(tr("词表中没有可用条目。").into());
    }
    Ok(entries)
}

impl Dictionary {
    pub fn load() -> Result<Self, String> {
        let mut dictionary = Self::default();
        match File::open(data_dir()?.join("dictionary.tsv")) {
            Ok(file) => dictionary.custom = parse_pack(&read_pack(file)?)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(crate::tr_format!(
                    "无法读取自定义词表：{error}",
                    "Could not read the custom word list: {error}"
                ));
            }
        }
        Ok(dictionary)
    }

    pub fn general_len(&self) -> usize {
        self.general.as_ref().map_or(0, GeneralPack::len)
    }
    pub fn set_general(&mut self, pack: Option<GeneralPack>) {
        self.general = pack;
    }
    pub fn replace_custom(&mut self, other: Dictionary) {
        self.custom = other.custom;
    }
    pub fn custom_len(&self) -> usize {
        self.custom.len()
    }
    pub fn remove_custom(&mut self) -> Result<(), String> {
        match std::fs::remove_file(data_dir()?.join("dictionary.tsv")) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.to_string()),
            _ => self.custom.clear(),
        }
        Ok(())
    }

    pub fn import_tsv(&mut self, source: &Path) -> Result<usize, String> {
        let text = read_pack(File::open(source).map_err(|e| {
            crate::tr_format!("无法打开词表：{e}", "Could not open the word list: {e}")
        })?)?;
        let parsed = parse_pack(&text)?;
        write_atomic(&data_dir()?.join("dictionary.tsv"), text.as_bytes()).map_err(|e| {
            crate::tr_format!(
                "保存自定义词表失败：{e}",
                "Could not save the custom word list: {e}"
            )
        })?;
        self.custom = parsed;
        Ok(self.custom.len())
    }

    pub fn lookup(&self, word: &str, match_lemma: bool) -> Option<Entry> {
        let key = normalize(word);
        let get = |candidate: &str| {
            self.custom
                .get(candidate)
                .cloned()
                .or_else(|| self.general.as_ref()?.lookup(candidate))
        };
        if let Some(entry) = get(&key) {
            return Some(entry);
        }
        if !match_lemma {
            return None;
        }
        let irregular = match key.as_str() {
            "was" | "were" | "are" | "is" | "been" => "be",
            "had" | "has" => "have",
            "did" | "done" => "do",
            "went" | "gone" => "go",
            "found" => "find",
            "made" => "make",
            "shown" => "show",
            "written" | "wrote" => "write",
            "ran" => "run",
            _ => "",
        };
        if let Some(entry) = get(irregular) {
            return Some(entry);
        }
        if let Some(stem) = key.strip_suffix("ies").or_else(|| key.strip_suffix("ied")) {
            if let Some(entry) = get(&format!("{stem}y")) {
                return Some(entry);
            }
        }
        if let Some(stem) = key.strip_suffix("ing").or_else(|| key.strip_suffix("ed")) {
            if let Some(entry) = get(stem).or_else(|| get(&format!("{stem}e"))) {
                return Some(entry);
            }
            if let Some(last) = stem.as_bytes().last().filter(|b| b.is_ascii_alphabetic()) {
                if let Some(shorter) = stem.strip_suffix(*last as char) {
                    if shorter.ends_with(*last as char) {
                        if let Some(entry) = get(shorter) {
                            return Some(entry);
                        }
                    }
                }
            }
        }
        for suffix in ["'s", "es", "s"] {
            if let Some(entry) = key.strip_suffix(suffix).and_then(get) {
                return Some(entry);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_prioritizes_exact_custom_words_and_handles_inflection() {
        let mut dict = Dictionary::default();
        dict.general = Some(GeneralPack::from_text("carry\t携带\t\ngiraffe\t长颈鹿\t\nrunning\t奔跑的\t\nsediment\t沉积物\t\nstop\t停止\t\n".into(), &Default::default()).unwrap());
        dict.custom = parse_pack("\u{feff}sediment\t自定义释义\r\n").unwrap();
        assert_eq!(
            dict.lookup("Sediment.", false).unwrap().definition,
            "自定义释义"
        );
        assert!(dict.lookup("sediments", false).is_none());
        assert_eq!(dict.lookup("sediments", true).unwrap().headword, "sediment");
        assert_eq!(dict.lookup("carried", true).unwrap().headword, "carry");
        assert_eq!(dict.lookup("running", true).unwrap().headword, "running");
        assert_eq!(dict.lookup("stopped", true).unwrap().headword, "stop");
        assert!(
            dict.lookup("giraffe", false)
                .unwrap()
                .definition
                .contains("頸")
                || dict
                    .lookup("giraffe", false)
                    .unwrap()
                    .definition
                    .contains("颈")
        );
        assert!(parse_pack("river\t河流\nmalformed").is_err());
    }
}
