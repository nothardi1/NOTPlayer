//! Offline English -> Sorani with Meta's NLLB-200 (600M, 8-bit) on ONNX Runtime.
//!
//! The model is licensed CC-BY-NC 4.0: fine in a free app, not in a paid one.

use crate::{http, subs::tidy_sorani, translate::Translator, Error, Result};
use ort::{
    session::{builder::GraphOptimizationLevel, Session, SessionInputValue},
    value::{DynValue, Tensor, ValueType},
};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::Path,
    sync::Mutex,
    time::Duration,
};
use tokenizers::Tokenizer;

const REPO: &str = "https://huggingface.co/Xenova/nllb-200-distilled-600M/resolve/main/";
const TOKENIZER: &str = "tokenizer.json";
const ENCODER: &str = "encoder_model_quantized.onnx";
const DECODER: &str = "decoder_model_merged_quantized.onnx";
/// Written last, so a half-finished download never counts as installed.
const READY: &str = "ready";

const EOS: i64 = 2;
const PAD: i64 = 1;
const SOURCE: &str = "eng_Latn";
const TARGET: &str = "ckb_Arab";
const MAX_TOKENS: usize = 160;

pub fn is_installed(dir: &Path) -> bool {
    dir.join(READY).exists()
}

/// Downloads the model (about 910 MB). Continues where an earlier try stopped.
pub fn install(dir: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<()> {
    fs::create_dir_all(dir)?;
    let files = [(TOKENIZER, 17_300_000u64), (ENCODER, 419_000_000), (DECODER, 476_000_000)];
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    let mut before = 0;
    for (name, estimate) in files {
        let folder = if name == TOKENIZER { "" } else { "onnx/" };
        let size = fetch(&format!("{REPO}{folder}{name}"), &dir.join(name), &mut |done, size| {
            progress(before + done, total - estimate + size)
        })?;
        total = total - estimate + size;
        before += size;
    }
    fs::write(dir.join(READY), b"1")?;
    Ok(())
}

fn fetch(url: &str, file: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<u64> {
    if let Ok(meta) = fs::metadata(file) {
        return Ok(meta.len());
    }
    let part = file.with_extension("part");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .user_agent(http::USER_AGENT)
        .build()
        .into();
    let have = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let net = |e: ureq::Error| Error::Network(e.to_string());
    http::init_tls();
    let mut res = agent.get(url).header("range", format!("bytes={have}-")).call().map_err(net)?;
    let status = res.status().as_u16();
    let resumed = status == 206;
    if !resumed && status != 200 {
        // 416 means the saved part does not match the file any more.
        if status == 416 {
            let _ = fs::remove_file(&part);
        }
        return Err(Error::Status { status, message: format!("could not download {url}") });
    }
    let start = if resumed { have } else { 0 };
    let length = res
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
        .ok_or_else(|| Error::Network("unknown download size".into()))?;
    let size = start + length;
    let mut out = fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part)?;
    let mut body = res.body_mut().as_reader();
    let (mut done, mut told) = (start, 0);
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = body.read(&mut buf).map_err(|e| Error::Network(e.to_string()))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        done += n as u64;
        if done - told > 2_000_000 {
            told = done;
            progress(done, size);
        }
    }
    out.sync_all()?;
    if done != size {
        return Err(Error::Network("the download stopped early".into()));
    }
    fs::rename(&part, file)?;
    progress(size, size);
    Ok(size)
}

pub struct Nllb {
    encoder: Mutex<Session>,
    decoder: Mutex<Session>,
    tokenizer: Tokenizer,
    source: i64,
    target: i64,
    /// Names of the attention cache inputs, with their fixed sizes.
    cache: Vec<CacheInput>,
}

struct CacheInput {
    input: String,
    output: String,
    heads: i64,
    size: i64,
}

fn err(e: impl std::fmt::Display) -> Error {
    Error::Offline(e.to_string())
}

impl Nllb {
    /// `runtime` is the ONNX Runtime library file. Without it, the path in the
    /// ORT_DYLIB_PATH variable is used.
    pub fn load(dir: &Path, runtime: Option<&Path>) -> Result<Self> {
        if !is_installed(dir) {
            return Err(Error::Offline("the offline model is not downloaded".into()));
        }
        // More threads than fast cores makes this slower and the film stutter.
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get() / 2).clamp(1, 8);
        let builder = match runtime {
            Some(file) => ort::init_from(file).map_err(err)?,
            None => ort::init(),
        };
        let env = builder.with_name("notplayer").with_telemetry(false).build().map_err(err)?;
        let open = |name: &str| -> Result<Session> {
            Session::builder(&env)
                .map_err(err)?
                .with_optimization_level(GraphOptimizationLevel::All)
                .map_err(err)?
                .with_intra_threads(threads)
                .map_err(err)?
                .commit_from_file(dir.join(name))
                .map_err(err)
        };
        let tokenizer = Tokenizer::from_file(dir.join(TOKENIZER)).map_err(err)?;
        let id = |t: &str| tokenizer.token_to_id(t).map(i64::from).ok_or_else(|| err(format!("no {t} token")));
        let (source, target) = (id(SOURCE)?, id(TARGET)?);
        let decoder = open(DECODER)?;
        let cache = decoder
            .inputs()
            .iter()
            .filter(|i| i.name().starts_with("past_key_values."))
            .map(|i| match i.dtype() {
                ValueType::Tensor { shape, .. } if shape.len() == 4 => Ok(CacheInput {
                    input: i.name().to_owned(),
                    output: i.name().replace("past_key_values", "present"),
                    heads: shape[1],
                    size: shape[3],
                }),
                _ => Err(err("unexpected model layout")),
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { encoder: Mutex::new(open(ENCODER)?), decoder: Mutex::new(decoder), tokenizer, source, target, cache })
    }

    /// Translates sentences together, which is several times faster than one by one.
    fn batch(&self, sentences: &[&str]) -> Result<Vec<String>> {
        let b = sentences.len();
        let rows: Vec<Vec<i64>> = sentences
            .iter()
            .map(|s| {
                let enc = self.tokenizer.encode(*s, false).map_err(err)?;
                let ids = enc.get_ids().iter().take(MAX_TOKENS).map(|i| *i as i64);
                Ok([self.source].into_iter().chain(ids).chain([EOS]).collect())
            })
            .collect::<Result<_>>()?;
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut ids = Vec::with_capacity(b * width);
        let mut mask = Vec::with_capacity(b * width);
        for r in &rows {
            ids.extend(r.iter().copied().chain(std::iter::repeat(PAD)).take(width));
            mask.extend((0..width).map(|i| (i < r.len()) as i64));
        }
        let ints = |shape: Vec<i64>, data: Vec<i64>| Tensor::from_array((shape, data)).map_err(err);
        let mask = ints(vec![b as i64, width as i64], mask)?.into_dyn();
        let ids = ints(vec![b as i64, width as i64], ids)?;

        let mut encoder = self.encoder.lock().unwrap();
        let mut encoded = encoder
            .run(vec![("input_ids", SessionInputValue::from(ids)), ("attention_mask", SessionInputValue::from(&mask))])
            .map_err(err)?;
        let hidden = encoded.remove("last_hidden_state").ok_or_else(|| err("no encoder output"))?;
        drop(encoded);
        drop(encoder);

        let mut past: HashMap<&str, DynValue> = HashMap::new();
        for c in &self.cache {
            let blank = vec![0f32; b * (c.heads * c.size) as usize];
            let t = Tensor::from_array((vec![b as i64, c.heads, 1, c.size], blank)).map_err(err)?;
            past.insert(&c.input, t.into_dyn());
        }

        // Generation starts with </s> followed by the language to write.
        let mut next: Vec<i64> = std::iter::repeat_n([EOS, self.target], b).flatten().collect();
        let mut out: Vec<Vec<i64>> = vec![Vec::new(); b];
        let mut finished = vec![false; b];
        let limit = (width * 3 + 8).min(MAX_TOKENS);
        let mut decoder = self.decoder.lock().unwrap();
        for step in 0..limit {
            let steps = next.len() / b;
            let tokens = ints(vec![b as i64, steps as i64], std::mem::take(&mut next))?;
            let cached = Tensor::from_array((vec![1i64], vec![step > 0])).map_err(err)?;
            let mut inputs: Vec<(&str, SessionInputValue)> = vec![
                ("input_ids", tokens.into()),
                ("encoder_attention_mask", (&mask).into()),
                ("encoder_hidden_states", (&hidden).into()),
                ("use_cache_branch", cached.into()),
            ];
            inputs.extend(past.iter().map(|(k, v)| (*k, v.into())));
            let mut result = decoder.run(inputs).map_err(err)?;

            let logits = result.remove("logits").ok_or_else(|| err("no decoder output"))?;
            let (shape, scores) = logits.try_extract_tensor::<f32>().map_err(err)?;
            let vocab = shape[2] as usize;
            next = Vec::with_capacity(b);
            for row in 0..b {
                if finished[row] {
                    next.push(PAD);
                    continue;
                }
                let at = (row * steps + steps - 1) * vocab;
                let token = pick(&scores[at..at + vocab], &out[row]);
                if token == EOS {
                    finished[row] = true;
                    next.push(PAD);
                } else {
                    out[row].push(token);
                    next.push(token);
                }
            }
            if finished.iter().all(|f| *f) {
                break;
            }
            for c in &self.cache {
                // The part about the English text is only computed in the first step.
                if step > 0 && c.input.contains(".encoder.") {
                    continue;
                }
                let v = result.remove(&c.output).ok_or_else(|| err("no attention cache"))?;
                past.insert(&c.input, v);
            }
        }
        out.iter()
            .map(|ids| {
                let ids: Vec<u32> = ids.iter().map(|i| *i as u32).collect();
                Ok(tidy_sorani(&self.tokenizer.decode(&ids, true).map_err(err)?))
            })
            .collect()
    }
}

/// Best next token, except one that would repeat a four-token phrase. Small
/// models otherwise sometimes get stuck saying the same thing forever.
fn pick(scores: &[f32], so_far: &[i64]) -> i64 {
    let repeats = |t: i64| {
        so_far.len() >= 3 && {
            let tail = &so_far[so_far.len() - 3..];
            so_far.windows(4).any(|w| w[..3] == *tail && w[3] == t)
        }
    };
    let mut banned: Vec<i64> = Vec::new();
    loop {
        let best = scores
            .iter()
            .enumerate()
            .filter(|(i, _)| !banned.contains(&(*i as i64)))
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or(EOS, |(i, _)| i as i64);
        if banned.len() >= 5 {
            return EOS;
        }
        if !repeats(best) {
            return best;
        }
        banned.push(best);
    }
}

/// The model was trained on single sentences, so a subtitle is cut into them.
/// Lines that start with a dash are different speakers and stay separate.
fn split(text: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let dialogue = lines.iter().any(|l| l.starts_with(['-', '–']));
    let groups: Vec<String> = if dialogue {
        let mut g: Vec<String> = Vec::new();
        for l in lines {
            match g.last_mut() {
                Some(last) if !l.starts_with(['-', '–']) => *last += &format!(" {l}"),
                _ => g.push(l.to_owned()),
            }
        }
        g
    } else {
        vec![lines.join(" ")]
    };
    groups
        .iter()
        .map(|g| {
            let mut out = vec![String::new()];
            let chars: Vec<char> = g.chars().collect();
            for (i, c) in chars.iter().enumerate() {
                if *c == ' ' && i > 0 && matches!(chars[i - 1], '.' | '!' | '?' | '…') && out.last().unwrap().len() > 3 {
                    out.push(String::new());
                } else {
                    out.last_mut().unwrap().push(*c);
                }
            }
            out.retain(|s| !s.is_empty());
            out
        })
        .collect()
}

/// Two balanced lines read better than one long one.
fn wrap(s: &str) -> String {
    if s.contains('\n') || s.chars().count() <= 42 {
        return s.to_owned();
    }
    let middle = s.len() / 2;
    match s.match_indices(' ').min_by_key(|(i, _)| i.abs_diff(middle)) {
        Some((i, _)) => format!("{}\n{}", &s[..i], &s[i + 1..]),
        None => s.to_owned(),
    }
}

impl Translator for Nllb {
    fn translate(&self, lines: &[String], _context: &[String]) -> Result<Vec<String>> {
        let parts: Vec<Vec<Vec<String>>> = lines.iter().map(|l| split(l)).collect();
        let bare = |s: &str| s.trim_start_matches(['-', '–', ' ']).to_owned();
        let sentences: Vec<String> = parts.iter().flatten().flatten().map(|s| bare(s)).collect();
        // Similar lengths together, so little time is lost on padding.
        let mut order: Vec<usize> =
            (0..sentences.len()).filter(|i| sentences[*i].chars().any(char::is_alphabetic)).collect();
        order.sort_by_key(|i| sentences[*i].len());
        let mut done = sentences.clone();
        for group in order.chunks(8) {
            let texts: Vec<&str> = group.iter().map(|i| sentences[*i].as_str()).collect();
            for (i, t) in group.iter().zip(self.batch(&texts)?) {
                if !t.is_empty() {
                    done[*i] = t;
                }
            }
        }
        let mut done = done.into_iter();
        Ok(parts
            .iter()
            .map(|groups| {
                let many = groups.len() > 1;
                let text: Vec<String> = groups
                    .iter()
                    .map(|g| {
                        let dash = if g.first().is_some_and(|s| s.starts_with(['-', '–'])) { "- " } else { "" };
                        let joined = done.by_ref().take(g.len()).collect::<Vec<_>>().join(" ");
                        format!("{dash}{joined}")
                    })
                    .collect();
                if many { text.join("\n") } else { wrap(&text.concat()) }
            })
            .collect())
    }

    fn id(&self) -> String {
        "nllb-600m".into()
    }
    fn batch_size(&self) -> usize {
        8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_sentences_and_speakers() {
        assert_eq!(split("Hello there. How\nare you?"), [["Hello there.", "How are you?"]]);
        assert_eq!(split("- Go!\n- No, you\ngo."), [vec!["- Go!"], vec!["- No, you go."]]);
        assert_eq!(split("Mr. Smith"), [["Mr. Smith"]]);
    }

    #[test]
    fn wraps_long_lines_near_the_middle() {
        let w = wrap("ئەمە ڕستەیەکی درێژە کە پێویستە لە دوو دێڕدا بنووسرێت بۆ خوێندنەوە");
        assert_eq!(w.lines().count(), 2);
        assert_eq!(wrap("کورت"), "کورت");
    }

    #[test]
    fn does_not_loop() {
        let scores = [0.0, 0.0, 0.1, 9.0, 0.5];
        assert_eq!(pick(&scores, &[3, 3, 3, 3]), 4);
        assert_eq!(pick(&scores, &[4, 1]), 3);
    }

    /// Runs the real decoding code on a tiny made-up model that copies its
    /// input, made by `tests/model/make.py`. See that file for how to run it.
    #[test]
    #[ignore]
    fn decoding_works_end_to_end() {
        let dir = std::env::var("NP_TEST_MODEL").expect("NP_TEST_MODEL");
        let m = Nllb::load(Path::new(&dir), None).unwrap();
        let lines: Vec<String> =
            ["hello world", "one two three four five six", "- yes .\n- no", "♪ 12", "hello . one two"].map(Into::into).to_vec();
        assert_eq!(m.translate(&lines, &[]).unwrap(), lines);
    }
}
