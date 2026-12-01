use super::{TSV_SIZE, check_cancel};
use crate::i18n::tr;
use std::{borrow::Cow, io::BufRead, sync::atomic::AtomicBool};

/// Decode one field of the pinned ECDICT CSV, including quoted commas and doubled quotes.
fn field<'a>(row: &mut &'a str) -> Result<Cow<'a, str>, String> {
    let record = *row;
    if let Some(quoted) = record.strip_prefix('"') {
        let bytes = quoted.as_bytes();
        let mut index = 0;
        while let Some(next) = quoted[index..].find('"') {
            let end = index + next;
            if bytes.get(end + 1) == Some(&b'"') {
                index = end + 2;
                continue;
            }
            let rest = &quoted[end + 1..];
            *row = rest
                .strip_prefix(',')
                .or_else(|| rest.is_empty().then_some(""))
                .ok_or(tr("词库 CSV 引号无效"))?;
            let value = &quoted[..end];
            return Ok(if index == 0 {
                Cow::Borrowed(value)
            } else {
                Cow::Owned(value.replace("\"\"", "\""))
            });
        }
        return Err(tr("词库 CSV 字段未结束").into());
    }
    let (value, rest) = record.split_once(',').unwrap_or((record, ""));
    *row = rest;
    Ok(Cow::Borrowed(value))
}

fn clean(value: &str) -> String {
    value
        .replace("\\n", "；")
        .replace(['\t', '\r', '\n'], " ")
        .trim_matches(' ')
        .to_owned()
}

fn accepts(word: &str) -> bool {
    word.split(['\'', '-'])
        .all(|part| !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphabetic()))
}

pub(super) fn convert(mut input: impl BufRead, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
    let mut row = String::new();
    input.read_line(&mut row).map_err(|e| e.to_string())?;
    if !row.starts_with("word,phonetic,definition,translation,") {
        return Err(tr("无法识别词库 CSV 表头").into());
    }
    let mut entries = String::with_capacity(TSV_SIZE);
    let mut offsets = Vec::new();
    let mut row_count = 0;
    loop {
        if row_count % 2048 == 0 {
            check_cancel(cancel)?;
        }
        row.clear();
        if input.read_line(&mut row).map_err(|e| e.to_string())? == 0 {
            break;
        }
        // Two quote marks within a field are escaped. A physical line with
        // an unpaired quote continues in the next line of the same CSV record.
        if row.bytes().filter(|&b| b == b'"').count() % 2 == 1 {
            loop {
                let from = row.len();
                check_cancel(cancel)?;
                if input.read_line(&mut row).map_err(|e| e.to_string())? == 0 {
                    return Err(tr("词库 CSV 行未结束").into());
                }
                if row[from..].bytes().filter(|&b| b == b'"').count() % 2 == 1 {
                    break;
                }
            }
        }
        row_count += 1;
        let mut fields = row.trim_end_matches(['\r', '\n']);
        let word = field(&mut fields)?;
        let word = word.trim_matches([' ', '\r', '\n', '\t']);
        if !accepts(word) {
            continue;
        }
        let phonetic = field(&mut fields)?;
        let _english = field(&mut fields)?;
        let definition = clean(&field(&mut fields)?);
        if definition.is_empty() {
            continue;
        }
        offsets.push(entries.len());
        entries.push_str(&word.to_ascii_lowercase());
        entries.push('\t');
        entries.push_str(&definition);
        entries.push('\t');
        entries.push_str(&clean(&phonetic));
        entries.push('\n');
    }
    check_cancel(cancel)?;
    let word_at = |offset: usize| entries[offset..].split_once('\t').unwrap().0;
    // Stable order keeps the first translated record for duplicate lowercase words.
    offsets.sort_by(|&a, &b| word_at(a).cmp(word_at(b)));
    let mut out = Vec::with_capacity(entries.len());
    let mut previous = "";
    for (i, offset) in offsets.into_iter().enumerate() {
        if i % 2048 == 0 {
            check_cancel(cancel)?;
        }
        let key = word_at(offset);
        if key != previous {
            let row = &entries[offset..];
            out.extend_from_slice(&row.as_bytes()[..=row.find('\n').unwrap()]);
            previous = key;
        }
    }
    Ok(out)
}
