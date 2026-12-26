//! Japanese lyrics in rōmaji, read on this computer rather than online. lindera, the Rust
//! port of the kuromoji analyzer, splits a line into words with the IPADIC dictionary and
//! gives each one's reading in context (滲んで is にじんで, 今日は is きょうは), which is
//! then written in Hepburn: っ doubles the consonant after it, は and へ said as particles
//! are "wa" and "e", and a verb keeps its endings (滲んで is "nijinde"). Kanji IPADIC has
//! no reading for (嗤う, 其処, 上々) are looked up in a list taken from UniDic, a larger
//! dictionary, of just those words (`assets/japanese/unidic.tsv`, 0.6 MB, built in). A line
//! with a word neither has goes to the online romanization instead.
//!
//! The dictionary is 47 MB, too big to build into the app: lindera's own build of it (a
//! 10.5 MB zip) is fetched from its release the first time romanization is on for a
//! Japanese song, checked against its SHA-256, and kept in the data folder.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

/// lindera's build of IPADIC for the lindera in Cargo.lock. Its format changes with
/// lindera's, so a new lindera needs these three from its `lindera-ipadic` crate's
/// `prebuilt.json` (a test checks the version).
const DICT: &str = "lindera-ipadic-7.4.2";
const URL: &str = "https://github.com/lindera/lindera/releases/download/v7.4.2/lindera-ipadic-7.4.2.zip";
const SHA256: &str = "351e03fb1b03381e61c44166dfb1b6b496c016a69d8c261b2cfe19d3a30b6446";
/// The zip is this big or it isn't the one: nothing past it is read.
const ZIP_BYTES: usize = 11 * 1024 * 1024;
/// The files lindera loads, and the dictionary's license.
const FILES: [&str; 10] = ["char_def.bin", "matrix.mtx", "dict.trie", "dict.valsidx", "dict.vals", "dict.wordsidx", "dict.words", "unk.bin", "metadata.json", "NOTICE.txt"];
/// After a download fails, how long before a song tries again.
const RETRY: Duration = Duration::from_secs(10 * 60);
/// How long a song's lyrics wait for the dictionary before going online.
const WAIT: Duration = Duration::from_secs(10);

/// Reads Japanese lines with the dictionary.
pub struct Reader(Segmenter);

struct State {
    reader: Option<Arc<Reader>>,
    failed: Option<Instant>,
}

static STATE: tokio::sync::Mutex<State> = tokio::sync::Mutex::const_new(State { reader: None, failed: None });

/// The dictionary, loaded once. With `fetch` it is downloaded first if it isn't here
/// yet; without, `None` until it is (and while a download is going). `None` too when it
/// can't be had, or isn't here within `WAIT`: a slow download goes on for the next song,
/// and this one's lines go online as before.
pub async fn reader(http: &reqwest::Client, data_dir: &Path, fetch: bool) -> Option<Arc<Reader>> {
    let (http, data_dir) = (http.clone(), data_dir.to_owned());
    let ready = tokio::spawn(async move { load(&http, &data_dir, fetch).await });
    tokio::time::timeout(WAIT, ready).await.ok()?.ok()?
}

async fn load(http: &reqwest::Client, data_dir: &Path, fetch: bool) -> Option<Arc<Reader>> {
    let mut state = if fetch { STATE.lock().await } else { STATE.try_lock().ok()? };
    if let Some(r) = &state.reader {
        return Some(r.clone());
    }
    let dir = data_dir.join(DICT);
    if !FILES.iter().all(|f| dir.join(f).is_file()) {
        if !fetch || state.failed.is_some_and(|t| t.elapsed() < RETRY) {
            return None;
        }
        if let Err(e) = download(http, data_dir).await {
            log::warn!("japanese: couldn't fetch the dictionary: {e:#}");
            state.failed = Some(Instant::now());
            return None;
        }
    }
    match lindera::dictionary::load_fs_dictionary(&dir) {
        Ok(d) => {
            let r = Arc::new(Reader(Segmenter::new(Mode::Normal, d, None)));
            state.reader = Some(r.clone());
            Some(r)
        }
        Err(e) => {
            log::warn!("japanese: couldn't load the dictionary: {e}");
            // Fetched again, after `RETRY`.
            let _ = std::fs::remove_dir_all(&dir);
            state.failed = Some(Instant::now());
            None
        }
    }
}

async fn download(http: &reqwest::Client, data_dir: &Path) -> anyhow::Result<()> {
    log::info!("japanese: downloading the dictionary");
    // Slow connections included: it's 10.5 MB.
    let mut resp = http.get(URL).timeout(Duration::from_secs(600)).send().await?.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        anyhow::ensure!(bytes.len() + chunk.len() <= ZIP_BYTES, "larger than {ZIP_BYTES} bytes");
        bytes.extend_from_slice(&chunk);
    }
    let got = format!("{:x}", Sha256::digest(&bytes));
    anyhow::ensure!(got == SHA256, "its SHA-256 is {got}, not {SHA256}");
    let data_dir = data_dir.to_owned();
    tokio::task::spawn_blocking(move || unpack(&bytes, &data_dir)).await?
}

/// The dictionary's files out of the zip, into a folder renamed into place once they're
/// all written, so the folder is whole when it's there. Older lindera versions' go.
fn unpack(zip: &[u8], data_dir: &Path) -> anyhow::Result<()> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(zip))?;
    let part = data_dir.join(format!("{DICT}.part"));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part)?;
    for f in FILES {
        let mut entry = zip.by_name(&format!("lindera-ipadic/{f}"))?;
        std::io::copy(&mut entry, &mut std::fs::File::create(part.join(f))?)?;
    }
    let dir = data_dir.join(DICT);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&part, &dir)?;
    for e in std::fs::read_dir(data_dir)?.flatten() {
        let name = e.file_name();
        if name.to_string_lossy().starts_with("lindera-ipadic-") && name != DICT {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
    log::info!("japanese: dictionary ready");
    Ok(())
}

impl Reader {
    /// `line` in rōmaji; `None` when a word in it has no reading.
    pub fn romanize(&self, line: &str) -> Option<String> {
        let line: String = line.nfkc().collect();
        romanize_with(&line, |run| self.words(run))
    }

    /// A run of Japanese in words. Where IPADIC leaves kanji without a reading, the longest
    /// word from UniDic's (`unidic`) that starts there, or on the word before (上 of 上々,
    /// 仄 of 仄暗い), takes its place, and IPADIC reads on after it.
    fn words(&self, run: &str) -> Option<Vec<Word>> {
        let mut out = Vec::new();
        let mut rest = run;
        loop {
            let mut tokens = self.0.segment(Cow::Borrowed(rest)).ok()?;
            let words: Vec<(usize, usize, Word)> = tokens
                .iter_mut()
                .map(|t| {
                    let surface = t.surface.to_string();
                    (t.byte_start, t.byte_end, Word::new(&surface, &t.details()))
                })
                .collect();
            let Some(i) = words.iter().position(|(_, _, w)| w.unread()) else {
                out.extend(words.into_iter().map(|(_, _, w)| w));
                return Some(out);
            };
            // From the word before only if the match takes in this one; from this one, any
            // match, and IPADIC may read what's left of it (喰 of 喰潰され, then 潰され).
            let (start, end) = (words[i].0, words[i].1);
            let (from, at, found) = [i.saturating_sub(1), i].into_iter().find_map(|from| {
                let at = words[from].0;
                unidic(&rest[at..]).filter(|w| at + w.surface.len() >= end || at == start).map(|w| (from, at, w))
            })?;
            out.extend(words.into_iter().take(from).map(|(_, _, w)| w));
            rest = &rest[at + found.surface.len()..];
            out.push(found);
            if rest.is_empty() {
                return Some(out);
            }
        }
    }
}

/// The longest of UniDic's words that IPADIC can't read (`assets/japanese/unidic.tsv`)
/// that `text` starts with.
fn unidic(text: &str) -> Option<Word> {
    // Kana compared as hiragana, so okurigana in katakana is found too: 掻ッ攫ッ is 掻っ攫っ.
    // Each kana is as long in either, so the lengths stay the text's.
    let hiragana = |s: &str| -> String { s.chars().map(|c| if matches!(c as u32, 0x30A1..=0x30F6) { char::from_u32(c as u32 - 0x60).unwrap_or(c) } else { c }).collect() };
    type Words = std::collections::HashMap<String, Vec<(&'static str, &'static str)>>;
    static WORDS: std::sync::OnceLock<(Words, usize)> = std::sync::OnceLock::new();
    let (words, longest) = WORDS.get_or_init(|| {
        let mut words = Words::new();
        for l in include_str!("../assets/japanese/unidic.tsv").lines().filter(|l| !l.starts_with('#')) {
            let mut f = l.split('\t');
            if let (Some(surface), Some(reading), Some(kind)) = (f.next(), f.next(), f.next()) {
                words.entry(hiragana(surface)).or_default().push((reading, kind));
            }
        }
        let longest = words.keys().map(String::len).max().unwrap_or(0);
        (words, longest)
    });
    let text_hiragana = hiragana(text);
    let ends = text_hiragana.char_indices().map(|(i, _)| i).skip(1).chain([text_hiragana.len()]).take_while(|&e| e <= *longest);
    let (len, readings) = ends.collect::<Vec<_>>().into_iter().rev().find_map(|e| words.get(&text_hiragana[..e]).map(|r| (e, r)))?;
    let surface = &text[..len];
    // A prefix only before a word: 仄暗い, but 仄 on its own.
    let before_word = text[len..].chars().next().is_some_and(japanese);
    let &(reading, kind) = readings.iter().find(|(_, k)| k.starts_with('p') == before_word).or(readings.first())?;
    let mut kind = kind.chars();
    let pos = match kind.next() {
        Some('v') => ("動詞", "自立"),
        Some('j') => ("形容詞", "自立"),
        Some('a') => ("名詞", "形容動詞語幹"),
        Some('d') => ("副詞", "一般"),
        Some('s') => ("名詞", "接尾"),
        Some('p') => ("接頭詞", "名詞接続"),
        Some('r') => ("名詞", "代名詞"),
        Some('i') => ("感動詞", ""),
        Some('c') => ("接続詞", ""),
        Some('t') => ("連体詞", ""),
        _ => ("名詞", "一般"),
    };
    let form = match kind.next() {
        Some('0') => "未然形",
        Some('1') => "連用形",
        Some('t') => "連用タ接続",
        Some('b') => "基本形",
        Some('k') => "仮定形",
        Some('m') => "命令ｅ",
        Some('g') => "ガル接続",
        _ => "",
    };
    Some(Word { surface: surface.to_owned(), pos: (pos.0.to_owned(), pos.1.to_owned()), form: form.to_owned(), reading: Some(reading.to_owned()) })
}

/// Whether the lines of a song are Japanese: those with kana, and with kanji alone when
/// the song is Japanese (the lyrics say so, or have kana elsewhere and don't say they're
/// Chinese; some Japanese lyrics say "en"). Kanji alone in a Chinese song are Chinese.
pub fn japanese_lines(lang: Option<&str>, lines: &[&str]) -> Vec<bool> {
    let kana = |s: &&str| s.chars().any(is_kana);
    let says = |code: &str| lang.and_then(|l| l.split(['-', '_']).next()).is_some_and(|l| l.eq_ignore_ascii_case(code));
    let song = says("ja") || (!says("zh") && lines.iter().any(kana));
    lines.iter().map(|l| kana(l) || (song && l.chars().any(is_kanji))).collect()
}

fn is_kana(c: char) -> bool {
    // Not ・, which is punctuation; with ー, which is said as part of a word, and the
    // half-width ones, which are made full-width before they're read.
    matches!(c as u32, 0x3041..=0x3096 | 0x309D..=0x309F | 0x30A1..=0x30FA | 0x30FC..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F)
}

fn is_kanji(c: char) -> bool {
    matches!(c as u32, 0x3005..=0x3007 | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3134F)
}

fn japanese(c: char) -> bool {
    is_kana(c) || is_kanji(c)
}

/// A word as IPADIC reads it.
#[derive(Debug)]
struct Word {
    surface: String,
    /// Part of speech and its first subcategory: 動詞 自立, 助詞 接続助詞, 名詞 接尾, …
    pos: (String, String),
    /// The form a verb or adjective is in: 連用形, 基本形, …
    form: String,
    /// In katakana, as it's said; `None` for a word the dictionary doesn't know.
    reading: Option<String>,
}

impl Word {
    /// From IPADIC's fields: part of speech (four), conjugation (two), base form, reading
    /// and pronunciation. A word it doesn't know has `*` or nothing past the first few.
    fn new(surface: &str, details: &[&str]) -> Self {
        let field = |i: usize| details.get(i).copied().filter(|f| !f.is_empty() && *f != "*");
        let text = |i: usize| field(i).unwrap_or_default().to_owned();
        // Symbols are their own "reading" (々 is 々): not one to say.
        let reading = field(7).filter(|r| r.chars().all(|c| matches!(c as u32, 0x30A1..=0x30FA | 0x30FC))).map(|r| said(r, field(8).unwrap_or(r)));
        Self { surface: surface.to_owned(), pos: (text(0), text(1)), form: text(5), reading }
    }

    /// A word with kanji the dictionary has no reading for.
    fn unread(&self) -> bool {
        self.reading.is_none() && self.surface.chars().any(is_kanji)
    }

    fn is(&self, pos: &str, sub: &str) -> bool {
        self.pos.0 == pos && (sub.is_empty() || self.pos.1 == sub)
    }
}

/// The reading, with は and へ as "wa" and "e" where they're said so (the particles,
/// こんにちは), from the pronunciation. Long vowels stay as written (とうきょう, not
/// とーきょー), as rōmaji for lyrics has them.
fn said(reading: &str, pron: &str) -> String {
    if reading.chars().count() != pron.chars().count() {
        return reading.to_owned();
    }
    reading
        .chars()
        .zip(pron.chars())
        .map(|(r, p)| match (r, p) {
            ('ハ', 'ワ') => 'ワ',
            ('ヘ', 'エ') => 'エ',
            _ => r,
        })
        .collect()
}

/// A line in rōmaji, its runs of Japanese read by `read` as words, the rest (Latin,
/// numbers, punctuation) kept as written, with Japanese punctuation made Latin.
fn romanize_with(line: &str, read: impl Fn(&str) -> Option<Vec<Word>>) -> Option<String> {
    // A digit on its own before Japanese is said as a counted number: 2人 is ふたり, 1つ ひとつ.
    let chars: Vec<char> = line.chars().collect();
    let line: String = (0..chars.len())
        .map(|i| match chars[i] {
            d @ '1'..='9' if (i == 0 || !chars[i - 1].is_alphanumeric()) && chars.get(i + 1).is_some_and(|&n| japanese(n)) => ['一', '二', '三', '四', '五', '六', '七', '八', '九'][d as usize - '1' as usize],
            c => c,
        })
        .collect();
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut ja: Vec<bool> = chars.iter().map(|&(_, c)| japanese(c)).collect();
    // A longer number is read with the Japanese after it, so that 年 in 100年 is its counter.
    for i in (0..chars.len()).rev() {
        if chars[i].1.is_ascii_digit() && ja.get(i + 1) == Some(&true) {
            ja[i] = true;
        }
    }
    let just: Vec<char> = chars.iter().map(|&(_, c)| c).collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let next = (i..chars.len()).find(|&k| ja[k] != ja[i]).unwrap_or(chars.len());
        let (start, c) = chars[i];
        let run = &line[start..chars.get(next).map_or(line.len(), |&(end, _)| end)];
        if ja[i] {
            // A space from what's before, unless that opens on this or ties onto it (a
            // bracket, an opening quote, a hyphen).
            if i > 0 && !just[i - 1].is_whitespace() && !ties(just[i - 1]) && !opens(&just, i - 1) {
                out.push(' ');
            }
            out.push_str(&romaji(&read(run)?)?);
        } else {
            // A space from the Japanese before, unless this closes on it or ties onto it
            // (、 ! 」 a closing quote, a hyphen).
            if !out.is_empty() && !ties(c) && (c.is_alphanumeric() || opens(&just, i)) {
                out.push(' ');
            }
            for c in run.chars() {
                // Japanese brackets have no space before them; Latin ones need it.
                if matches!(c, '「' | '『' | '【') && out.ends_with(|b: char| !b.is_whitespace() && !matches!(b, '"' | '[' | '(')) {
                    out.push(' ');
                }
                match c {
                    '、' => out.push_str(", "),
                    '。' => out.push_str(". "),
                    '「' | '」' | '『' | '』' => out.push('"'),
                    '【' => out.push('['),
                    '】' => out.push(']'),
                    '・' => out.push(' '),
                    '〜' => out.push('~'),
                    c => out.push(c),
                }
            }
        }
        i = next;
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // Other scripts in the line (あ 안녕) aren't read here: the line goes online whole.
    (!out.is_empty() && !crate::translate::non_latin(&out)).then_some(out)
}

/// Whether `chars[i]` opens on what follows: a bracket, or a straight quote at the start
/// or after a space or bracket (after a word, it closes).
fn opens(chars: &[char], i: usize) -> bool {
    let bracket = |c: char| matches!(c, '(' | '[' | '{' | '<' | '“' | '‘' | '「' | '『' | '【' | '〈' | '《');
    let quote = |c: char| matches!(c, '"' | '\'');
    if !quote(chars[i]) {
        return bracket(chars[i]);
    }
    chars[..i].iter().rev().find(|&&c| !quote(c)).is_none_or(|&c| c.is_whitespace() || bracket(c))
}

/// Joins the words on either side without a space: Aid-聖-Rising, 君~.
fn ties(c: char) -> bool {
    matches!(c, '-' | '‐' | '‑' | '–' | '—' | '−' | '~' | '〜' | '/' | '_' | '=' | '+' | '&' | '*')
}

/// Words in rōmaji, a space between them. A word takes on what is written as part of it:
/// a verb's or adjective's endings (た, ない, て, れる, てる), a suffix (たち, 度), the
/// next digit of a number, the word after a prefix (お, ご), and whatever follows a っ,
/// which doubles its first consonant.
fn romaji(words: &[Word]) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    let mut kana = String::new();
    let mut prev: Option<&Word> = None;
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        // 一人 and 二人 come as a number and a counter, read いちにん and ににん.
        let counted = match (w.surface.as_str(), words.get(i + 1)) {
            ("一", Some(n)) if w.is("名詞", "数") && n.surface == "人" && n.is("名詞", "接尾") => Some("ヒトリ"),
            ("二", Some(n)) if w.is("名詞", "数") && n.surface == "人" && n.is("名詞", "接尾") => Some("フタリ"),
            _ => None,
        };
        let reading = match counted {
            Some(r) => {
                i += 1;
                r.to_owned()
            }
            None => match &w.reading {
                // 何 is なに and なん alike to the dictionary; it's said なん before a t, d or n
                // sound (何の, 何だ, 何と), なに before the rest (何が, 何も, 何に).
                Some(r) if w.surface == "何" && r == "ナニ" && words.get(i + 1).and_then(|n| n.reading.as_deref()).is_some_and(|n| n.starts_with(['タ', 'チ', 'ツ', 'テ', 'ト', 'ダ', 'デ', 'ド', 'ナ', 'ヌ', 'ネ', 'ノ'])) => "ナン".to_owned(),
                Some(r) => r.clone(),
                // Kana the dictionary doesn't know (names, made-up words) read as written.
                None if w.surface.chars().all(is_kana) => katakana(&w.surface),
                // A number in digits, as written.
                None if w.surface.chars().all(|c| c.is_ascii_digit()) => {
                    if !kana.is_empty() {
                        out.push(hepburn(&kana));
                        kana.clear();
                    }
                    out.push(w.surface.clone());
                    prev = Some(w);
                    i += 1;
                    continue;
                }
                None => return None,
            },
        };
        // Kana the dictionary split off from the sound it belongs to: でゅ, かわいー.
        let tail = reading.starts_with(['ァ', 'ィ', 'ゥ', 'ェ', 'ォ', 'ャ', 'ュ', 'ョ', 'ヮ', 'ー']);
        if !tail && !prev.is_some_and(|p| joins(p, w, &kana)) && !kana.is_empty() {
            out.push(hepburn(&kana));
            kana.clear();
        }
        kana.push_str(&reading);
        prev = Some(w);
        i += 1;
    }
    if !kana.is_empty() {
        out.push(hepburn(&kana));
    }
    Some(out.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))
}

fn joins(prev: &Word, w: &Word, kana: &str) -> bool {
    let te = |w: &Word| w.is("助詞", "") && matches!(w.surface.as_str(), "て" | "で" | "ば" | "ちゃ" | "じゃ");
    let conjugated = prev.is("動詞", "") || prev.is("形容詞", "") || prev.is("助動詞", "") || te(prev);
    // Endings go on a word that isn't in its dictionary form: 行かない, 行った, 行きます,
    // but 行くだろう, 行くでしょ, ないなら.
    let ending = conjugated && prev.form != "基本形";
    let explaining = |w: &Word| w.surface == "ん" && w.is("名詞", "非自立");
    let loanword = |w: &Word| !w.surface.is_empty() && w.surface.chars().all(|c| matches!(c as u32, 0x30A1..=0x30FA | 0x30FC));
    kana.ends_with('ッ')
        || prev.is("接頭詞", "")
        || w.is("名詞", "接尾")
        || w.is("形容詞", "接尾")
        // がる, めく, させる, られる.
        || w.is("動詞", "接尾")
        || (w.is("名詞", "数") && prev.is("名詞", "数"))
        // Katakana the dictionary cuts into a scrap of a word and another: エンドレス isn't
        // エン and ドレス, ミライ isn't ミ and ライ. Two whole words stay apart: ブラック ジョーク.
        || (loanword(prev) && loanword(w) && prev.surface.chars().count().min(w.surface.chars().count()) <= 2)
        || (ending && w.is("助動詞", ""))
        || (conjugated && te(w))
        || (conjugated && explaining(w))
        || (conjugated && w.is("助詞", "並立助詞") && matches!(w.surface.as_str(), "たり" | "だり"))
        // A verb after a verb: 見つめ合う, 押し殺す, 愛してる, 食べちゃう, 生きづらい.
        || (prev.is("動詞", "") && (w.is("動詞", "非自立") || w.is("形容詞", "非自立") || (prev.form == "連用形" && w.is("動詞", "自立"))))
        // ない after a verb that the dictionary takes for the adjective: 騙せない.
        || (prev.is("動詞", "") && w.is("形容詞", "自立") && w.surface.starts_with('な'))
        // ている and ていく said short, which the dictionary leaves as る, く or て…: 待ってる,
        // 生きてく. Not いる, くる or しまう in full: 見ていた is "mite ita".
        || (te(prev) && w.is("動詞", "非自立") && (matches!(w.surface.as_str(), "る" | "く") || w.surface.starts_with('て')))
        // 〜んだ, 〜んです.
        || (explaining(prev) && w.is("助動詞", ""))
}

fn katakana(s: &str) -> String {
    s.chars().map(|c| if matches!(c as u32, 0x3041..=0x3096 | 0x309D..=0x309E) { char::from_u32(c as u32 + 0x60).unwrap_or(c) } else { c }).collect()
}

/// Katakana in Hepburn, as rōmaji for lyrics writes it: ん before a vowel or y is "n'",
/// っ doubles the consonant after it ("tch" before ch) and is dropped where none follows,
/// ー repeats the vowel before it, and を is "o".
fn hepburn(kana: &str) -> String {
    let mut chars: Vec<char> = Vec::new();
    for c in kana.chars() {
        // ゝ and ゞ repeat the kana before them, ゞ voiced: いすゞ is いすず.
        const VOICED: [(char, char); 20] = [
            ('カ', 'ガ'), ('キ', 'ギ'), ('ク', 'グ'), ('ケ', 'ゲ'), ('コ', 'ゴ'), ('サ', 'ザ'), ('シ', 'ジ'), ('ス', 'ズ'), ('セ', 'ゼ'), ('ソ', 'ゾ'),
            ('タ', 'ダ'), ('チ', 'ヂ'), ('ツ', 'ヅ'), ('テ', 'デ'), ('ト', 'ド'), ('ハ', 'バ'), ('ヒ', 'ビ'), ('フ', 'ブ'), ('ヘ', 'ベ'), ('ホ', 'ボ'),
        ];
        let repeat = chars.last().copied().filter(|_| matches!(c, 'ヽ' | 'ヾ'));
        chars.push(match repeat {
            Some(p) if c == 'ヾ' => VOICED.iter().find(|(k, _)| *k == p).map_or(p, |&(_, v)| v),
            Some(p) => p,
            None => c,
        });
    }
    let mut syllables: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some(&(_, r)) = chars.get(i..i + 2).and_then(|pair| DIGRAPHS.iter().find(|(k, _)| k.chars().eq(pair.iter().copied()))) {
            syllables.push(r);
            i += 2;
            continue;
        }
        syllables.push(match chars[i] {
            'ッ' => "ッ",
            'ン' => "ン",
            'ー' => "ー",
            c => SINGLE.iter().find(|(k, _)| *k == c).map_or("", |(_, r)| r),
        });
        i += 1;
    }
    let mut out = String::new();
    for (i, s) in syllables.iter().enumerate() {
        let next = syllables.get(i + 1).copied().unwrap_or_default();
        match *s {
            "ッ" => match next.chars().next() {
                Some(c) if next.starts_with("ch") => out.push(if c == 'c' { 't' } else { c }),
                Some(c) if !"aeiouッンー".contains(c) => out.push(c),
                _ => {}
            },
            "ン" => {
                out.push('n');
                if next.starts_with(['a', 'i', 'u', 'e', 'o', 'y']) {
                    out.push('\'');
                }
            }
            "ー" => {
                if let Some(v) = out.chars().last().filter(|c| "aiueo".contains(*c)) {
                    out.push(v);
                }
            }
            s => out.push_str(s),
        }
    }
    out
}

/// Two kana said as one syllable: a consonant and a small ャュョ, or the sounds katakana
/// spells for loanwords.
const DIGRAPHS: &[(&str, &str)] = &[
    ("キャ", "kya"), ("キュ", "kyu"), ("キョ", "kyo"), ("ギャ", "gya"), ("ギュ", "gyu"), ("ギョ", "gyo"),
    ("シャ", "sha"), ("シュ", "shu"), ("ショ", "sho"), ("シェ", "she"), ("ジャ", "ja"), ("ジュ", "ju"), ("ジョ", "jo"), ("ジェ", "je"),
    ("チャ", "cha"), ("チュ", "chu"), ("チョ", "cho"), ("チェ", "che"), ("ヂャ", "ja"), ("ヂュ", "ju"), ("ヂョ", "jo"),
    ("ニャ", "nya"), ("ニュ", "nyu"), ("ニョ", "nyo"), ("ヒャ", "hya"), ("ヒュ", "hyu"), ("ヒョ", "hyo"),
    ("ビャ", "bya"), ("ビュ", "byu"), ("ビョ", "byo"), ("ピャ", "pya"), ("ピュ", "pyu"), ("ピョ", "pyo"),
    ("ミャ", "mya"), ("ミュ", "myu"), ("ミョ", "myo"), ("リャ", "rya"), ("リュ", "ryu"), ("リョ", "ryo"),
    ("ファ", "fa"), ("フィ", "fi"), ("フェ", "fe"), ("フォ", "fo"), ("フュ", "fyu"),
    ("ティ", "ti"), ("ディ", "di"), ("トゥ", "tu"), ("ドゥ", "du"), ("テュ", "tyu"), ("デュ", "dyu"),
    ("ウィ", "wi"), ("ウェ", "we"), ("ウォ", "wo"), ("イェ", "ye"),
    ("ヴァ", "va"), ("ヴィ", "vi"), ("ヴェ", "ve"), ("ヴォ", "vo"), ("ヴュ", "vyu"),
    ("ツァ", "tsa"), ("ツィ", "tsi"), ("ツェ", "tse"), ("ツォ", "tso"),
    ("クァ", "kwa"), ("クィ", "kwi"), ("クェ", "kwe"), ("クォ", "kwo"), ("グァ", "gwa"),
    ("スィ", "si"), ("ズィ", "zi"),
];

const SINGLE: &[(char, &str)] = &[
    ('ア', "a"), ('イ', "i"), ('ウ', "u"), ('エ', "e"), ('オ', "o"),
    ('カ', "ka"), ('キ', "ki"), ('ク', "ku"), ('ケ', "ke"), ('コ', "ko"),
    ('ガ', "ga"), ('ギ', "gi"), ('グ', "gu"), ('ゲ', "ge"), ('ゴ', "go"),
    ('サ', "sa"), ('シ', "shi"), ('ス', "su"), ('セ', "se"), ('ソ', "so"),
    ('ザ', "za"), ('ジ', "ji"), ('ズ', "zu"), ('ゼ', "ze"), ('ゾ', "zo"),
    ('タ', "ta"), ('チ', "chi"), ('ツ', "tsu"), ('テ', "te"), ('ト', "to"),
    ('ダ', "da"), ('ヂ', "ji"), ('ヅ', "zu"), ('デ', "de"), ('ド', "do"),
    ('ナ', "na"), ('ニ', "ni"), ('ヌ', "nu"), ('ネ', "ne"), ('ノ', "no"),
    ('ハ', "ha"), ('ヒ', "hi"), ('フ', "fu"), ('ヘ', "he"), ('ホ', "ho"),
    ('バ', "ba"), ('ビ', "bi"), ('ブ', "bu"), ('ベ', "be"), ('ボ', "bo"),
    ('パ', "pa"), ('ピ', "pi"), ('プ', "pu"), ('ペ', "pe"), ('ポ', "po"),
    ('マ', "ma"), ('ミ', "mi"), ('ム', "mu"), ('メ', "me"), ('モ', "mo"),
    ('ヤ', "ya"), ('ユ', "yu"), ('ヨ', "yo"),
    ('ラ', "ra"), ('リ', "ri"), ('ル', "ru"), ('レ', "re"), ('ロ', "ro"),
    ('ワ', "wa"), ('ヰ', "i"), ('ヱ', "e"), ('ヲ', "o"), ('ヴ', "vu"),
    ('ァ', "a"), ('ィ', "i"), ('ゥ', "u"), ('ェ', "e"), ('ォ', "o"),
    ('ャ', "ya"), ('ュ', "yu"), ('ョ', "yo"), ('ヮ', "wa"), ('ヵ', "ka"), ('ヶ', "ke"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Words as IPADIC gives them, a `surface<TAB>fields` line each (copied from
    /// lindera's output for these lines).
    fn words(tsv: &str) -> Vec<Word> {
        tsv.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| {
                let (surface, fields) = l.split_once('\t').unwrap();
                Word::new(surface, &fields.split(',').collect::<Vec<_>>())
            })
            .collect()
    }

    /// `line` read with the words for each of its Japanese runs, in order, normalized the
    /// way `Reader::romanize` does it first.
    fn read(line: &str, runs: &[&str]) -> Option<String> {
        let line: String = line.nfkc().collect();
        let runs = std::cell::RefCell::new(runs.iter());
        romanize_with(&line, |_| Some(words(runs.borrow_mut().next().unwrap())))
    }

    #[test]
    fn kanji_are_read_as_japanese_in_context() {
        // Not as Chinese (滲 as "shen"), and not one by one.
        let r = read(
            "滲んで消えた",
            &["滲ん\t動詞,自立,*,*,五段・マ行,連用タ接続,滲む,ニジン,ニジン
               で\t助詞,接続助詞,*,*,*,*,で,デ,デ
               消え\t動詞,自立,*,*,一段,連用形,消える,キエ,キエ
               た\t助動詞,*,*,*,特殊・タ,基本形,た,タ,タ"],
        );
        assert_eq!(r.as_deref(), Some("nijinde kieta"));
        let r = read(
            "今日は雨が降っている",
            &["今日\t名詞,副詞可能,*,*,*,*,今日,キョウ,キョー
               は\t助詞,係助詞,*,*,*,*,は,ハ,ワ
               雨\t名詞,一般,*,*,*,*,雨,アメ,アメ
               が\t助詞,格助詞,一般,*,*,*,が,ガ,ガ
               降っ\t動詞,自立,*,*,五段・ラ行,連用タ接続,降る,フッ,フッ
               て\t助詞,接続助詞,*,*,*,*,て,テ,テ
               いる\t動詞,非自立,*,*,一段,基本形,いる,イル,イル"],
        );
        assert_eq!(r.as_deref(), Some("kyou wa ame ga futte iru"));
    }

    #[test]
    fn small_tsu_doubles_the_next_consonant_or_is_dropped() {
        let r = read(
            "ずっと待ってたんだ",
            &["ずっと\t副詞,一般,*,*,*,*,ずっと,ズット,ズット
               待っ\t動詞,自立,*,*,五段・タ行,連用タ接続,待つ,マッ,マッ
               て\t助詞,接続助詞,*,*,*,*,て,テ,テ
               たん\t名詞,一般,*,*,*,*,たん,タン,タン
               だ\t助動詞,*,*,*,特殊・ダ,基本形,だ,ダ,ダ"],
        );
        assert_eq!(r.as_deref(), Some("zutto matte tan da"));
        // Not "a~tsu".
        assert_eq!(read("あっ!", &["あっ\t感動詞,*,*,*,*,*,あっ,アッ,アッ"]).as_deref(), Some("a!"));
        assert_eq!(hepburn("マッチ"), "matchi");
        assert_eq!(hepburn("イッショ"), "issho");
    }

    #[test]
    fn small_kana_and_long_marks_stay_with_the_sound_before_them() {
        // The dictionary doesn't know these words and cuts them before ゅ or ー.
        let r = read(
            "しゅびでゅび",
            &["しゅび\t名詞,一般,*,*,*,*,しゅび,シュビ,シュビ
               で\t助詞,格助詞,一般,*,*,*,で,デ,デ
               ゅび\t名詞,一般,*,*,*,*,*,*,*"],
        );
        assert_eq!(r.as_deref(), Some("shubi dyubi"));
        let r = read(
            "かわいーね",
            &["かわい\t形容詞,自立,*,*,形容詞・イ段,ガル接続,かわいい,カワイ,カワイ
               ー\t名詞,一般,*,*,*,*,*,*,*
               ね\t助詞,終助詞,*,*,*,*,ね,ネ,ネ"],
        );
        assert_eq!(r.as_deref(), Some("kawaii ne"));
    }

    #[test]
    fn quotes_hyphens_and_brackets_space_like_the_text() {
        // A straight quote after a word closes; one at the start opens.
        let r = read(
            "\"あたしだけ\"じゃなきゃ",
            &[
                "あたし\t名詞,代名詞,一般,*,*,*,あたし,アタシ,アタシ
                 だけ\t助詞,副助詞,*,*,*,*,だけ,ダケ,ダケ",
                "じゃ\t接続詞,*,*,*,*,*,じゃ,ジャ,ジャ
                 なきゃ\t形容詞,自立,*,*,形容詞・アウオ段,仮定縮約２,ない,ナキャ,ナキャ",
            ],
        );
        assert_eq!(r.as_deref(), Some("\"atashi dake\" ja nakya"));
        // Not "Lie- heishi-War".
        assert_eq!(read("Lie-兵士-War", &["兵士\t名詞,一般,*,*,*,*,兵士,ヘイシ,ヘイシ"]).as_deref(), Some("Lie-heishi-War"));
        // Not "yume?\"yume\"".
        let dream = "夢\t名詞,一般,*,*,*,*,夢,ユメ,ユメ";
        assert_eq!(read("夢？「夢」", &[dream, dream]).as_deref(), Some("yume? \"yume\""));
    }

    #[test]
    fn nan_before_t_d_and_n_and_nani_before_the_rest() {
        let what = "何\t名詞,代名詞,一般,*,*,*,何,ナニ,ナニ";
        let r = read("何の意味", &[&format!("{what}\nの\t助詞,連体化,*,*,*,*,の,ノ,ノ\n意味\t名詞,サ変接続,*,*,*,*,意味,イミ,イミ")]);
        assert_eq!(r.as_deref(), Some("nan no imi"));
        assert_eq!(read("何が", &[&format!("{what}\nが\t助詞,格助詞,一般,*,*,*,が,ガ,ガ")]).as_deref(), Some("nani ga"));
    }

    #[test]
    fn endings_stay_on_a_conjugated_word_but_not_on_its_dictionary_form() {
        let r = read(
            "わかるでしょ",
            &["わかる\t動詞,自立,*,*,五段・ラ行,基本形,わかる,ワカル,ワカル
               でしょ\t助動詞,*,*,*,特殊・デス,未然形,です,デショ,デショ"],
        );
        assert_eq!(r.as_deref(), Some("wakaru desho"));
        let r = read(
            "逸らさないで",
            &["逸らさ\t動詞,自立,*,*,五段・サ行,未然形,逸らす,ソラサ,ソラサ
               ない\t助動詞,*,*,*,特殊・ナイ,基本形,ない,ナイ,ナイ
               で\t助詞,接続助詞,*,*,*,*,で,デ,デ"],
        );
        assert_eq!(r.as_deref(), Some("sorasanaide"));
        // いる in full is a word of its own; only ている said short (てる, てく) joins.
        let r = read(
            "思い出していた",
            &["思い出し\t動詞,自立,*,*,五段・サ行,連用形,思い出す,オモイダシ,オモイダシ
               て\t助詞,接続助詞,*,*,*,*,て,テ,テ
               い\t動詞,非自立,*,*,一段,連用形,いる,イ,イ
               た\t助動詞,*,*,*,特殊・タ,基本形,た,タ,タ"],
        );
        assert_eq!(r.as_deref(), Some("omoidashite ita"));
        let r = read(
            "痛がって",
            &["痛\t形容詞,自立,*,*,形容詞・アウオ段,ガル接続,痛い,イタ,イタ
               がっ\t動詞,接尾,*,*,五段・ラ行,連用タ接続,がる,ガッ,ガッ
               て\t助詞,接続助詞,*,*,*,*,て,テ,テ"],
        );
        assert_eq!(r.as_deref(), Some("itagatte"));
        let r = read(
            "撫でたり",
            &["撫で\t動詞,自立,*,*,一段,連用形,撫でる,ナデ,ナデ
               たり\t助詞,並立助詞,*,*,*,*,たり,タリ,タリ"],
        );
        assert_eq!(r.as_deref(), Some("nadetari"));
    }

    #[test]
    fn katakana_cut_into_scraps_is_one_word() {
        let r = read(
            "交わるミライ",
            &["交わる\t動詞,自立,*,*,五段・ラ行,基本形,交わる,マジワル,マジワル
               ミ\t名詞,一般,*,*,*,*,ミ,ミ,ミ
               ライ\t名詞,一般,*,*,*,*,ライ,ライ,ライ"],
        );
        assert_eq!(r.as_deref(), Some("majiwaru mirai"));
        let r = read(
            "ブラックジョーク",
            &["ブラック\t名詞,一般,*,*,*,*,ブラック,ブラック,ブラック
               ジョーク\t名詞,一般,*,*,*,*,ジョーク,ジョーク,ジョーク"],
        );
        assert_eq!(r.as_deref(), Some("burakku jooku"));
    }

    #[test]
    fn iteration_marks_are_read_or_the_line_goes_online() {
        // 々 the dictionary doesn't know with its kanji is no reading at all, not dropped.
        let r = read(
            "禍々",
            &["禍\t名詞,一般,*,*,*,*,禍,ワザワイ,ワザワイ
               々\t記号,一般,*,*,*,*,々,々,々"],
        );
        assert_eq!(r, None);
        assert_eq!(hepburn(&katakana("いすゞ")), "isuzu");
        assert_eq!(hepburn(&katakana("こゝろ")), "kokoro");
    }

    #[test]
    fn kanji_ipadic_cannot_read_are_found_in_unidic() {
        let found = |text: &str| unidic(text).map(|w| (w.surface, w.reading.unwrap_or_default()));
        assert_eq!(found("嗤うあなたへ"), Some(("嗤う".into(), "ワラウ".into())));
        assert_eq!(found("上々"), Some(("上々".into(), "ジョウジョウ".into())));
        // Okurigana in katakana.
        assert_eq!(found("掻ッ攫ッポイ"), Some(("掻ッ攫ッ".into(), "カッサラッ".into())));
        // A prefix before a word, and the noun on its own.
        assert_eq!(found("仄暗い"), Some(("仄".into(), "ホノ".into())));
        assert_eq!(found("仄"), Some(("仄".into(), "ソク".into())));
        assert_eq!(found("今日"), None);
    }

    #[test]
    fn particles_are_written_as_said() {
        let r = read(
            "明日へ夢を",
            &["明日\t名詞,副詞可能,*,*,*,*,明日,アシタ,アシタ
               へ\t助詞,格助詞,一般,*,*,*,へ,ヘ,エ
               夢\t名詞,一般,*,*,*,*,夢,ユメ,ユメ
               を\t助詞,格助詞,一般,*,*,*,を,ヲ,ヲ"],
        );
        assert_eq!(r.as_deref(), Some("ashita e yume o"));
        assert_eq!(read("こんにちは", &["こんにちは\t感動詞,*,*,*,*,*,こんにちは,コンニチハ,コンニチワ"]).as_deref(), Some("konnichiwa"));
        // Long vowels as spelled, not as the pronunciation's ー.
        assert_eq!(read("東京", &["東京\t名詞,固有名詞,地域,一般,*,*,東京,トウキョウ,トーキョー"]).as_deref(), Some("toukyou"));
    }

    #[test]
    fn verbs_keep_their_endings() {
        let r = read(
            "愛してるって言われた",
            &["愛し\t動詞,自立,*,*,五段・サ行,連用形,愛す,アイシ,アイシ
               てる\t動詞,非自立,*,*,一段,基本形,てる,テル,テル
               って\t助詞,格助詞,連語,*,*,*,って,ッテ,ッテ
               言わ\t動詞,自立,*,*,五段・ワ行促音便,未然形,言う,イワ,イワ
               れ\t動詞,接尾,*,*,一段,連用形,れる,レ,レ
               た\t助動詞,*,*,*,特殊・タ,基本形,た,タ,タ"],
        );
        assert_eq!(r.as_deref(), Some("aishiteru tte iwareta"));
        let r = read(
            "好きなんだ",
            &["好き\t名詞,形容動詞語幹,*,*,*,*,好き,スキ,スキ
               な\t助動詞,*,*,*,特殊・ダ,体言接続,だ,ナ,ナ
               ん\t名詞,非自立,一般,*,*,*,ん,ン,ン
               だ\t助動詞,*,*,*,特殊・ダ,基本形,だ,ダ,ダ"],
        );
        assert_eq!(r.as_deref(), Some("suki nanda"));
        let r = read(
            "終わらないで",
            &["終わら\t動詞,自立,*,*,五段・ラ行,未然形,終わる,オワラ,オワラ
               ない\t助動詞,*,*,*,特殊・ナイ,基本形,ない,ナイ,ナイ
               で\t助詞,終助詞,*,*,*,*,で,デ,デ"],
        );
        assert_eq!(r.as_deref(), Some("owaranaide"));
        let r = read(
            "押し殺して生きてく",
            &["押し\t動詞,自立,*,*,五段・サ行,連用形,押す,オシ,オシ
               殺し\t動詞,自立,*,*,五段・サ行,連用形,殺す,コロシ,コロシ
               て\t助詞,接続助詞,*,*,*,*,て,テ,テ
               生き\t動詞,自立,*,*,一段,連用形,生きる,イキ,イキ
               て\t助詞,接続助詞,*,*,*,*,て,テ,テ
               く\t動詞,非自立,*,*,カ変・クル,基本形,くる,ク,ク"],
        );
        assert_eq!(r.as_deref(), Some("oshikoroshite ikiteku"));
    }

    #[test]
    fn numbers_are_read_with_their_counters() {
        let r = read(
            "二人で",
            &["二\t名詞,数,*,*,*,*,二,ニ,ニ
               人\t名詞,接尾,助数詞,*,*,*,人,ニン,ニン
               で\t助動詞,*,*,*,特殊・ダ,連用形,だ,デ,デ"],
        );
        assert_eq!(r.as_deref(), Some("futari de"));
        let r = read(
            "2人で",
            &["二\t名詞,数,*,*,*,*,二,ニ,ニ
               人\t名詞,接尾,助数詞,*,*,*,人,ニン,ニン
               で\t助動詞,*,*,*,特殊・ダ,連用形,だ,デ,デ"],
        );
        assert_eq!(r.as_deref(), Some("futari de"));
        let r = read(
            "100年先も",
            &["100\t名詞,数,*,*,*,*,*,*,*
               年\t名詞,接尾,助数詞,*,*,*,年,ネン,ネン
               先\t名詞,接尾,一般,*,*,*,先,サキ,サキ
               も\t助詞,係助詞,*,*,*,*,も,モ,モ"],
        );
        assert_eq!(r.as_deref(), Some("100 nensaki mo"));
        let r = read(
            "何度でも",
            &["何\t名詞,数,*,*,*,*,何,ナン,ナン
               度\t名詞,接尾,助数詞,*,*,*,度,ド,ド
               でも\t助詞,副助詞,*,*,*,*,でも,デモ,デモ"],
        );
        assert_eq!(r.as_deref(), Some("nando demo"));
    }

    #[test]
    fn latin_and_punctuation_stay_as_written() {
        let r = read(
            "I'm in love 君が好き、「さよなら」",
            &[
                "君\t名詞,代名詞,一般,*,*,*,君,キミ,キミ
                 が\t助詞,格助詞,一般,*,*,*,が,ガ,ガ
                 好き\t名詞,形容動詞語幹,*,*,*,*,好き,スキ,スキ",
                "さよなら\t感動詞,*,*,*,*,*,さよなら,サヨナラ,サヨナラ",
            ],
        );
        assert_eq!(r.as_deref(), Some("I'm in love kimi ga suki, \"sayonara\""));
    }

    #[test]
    fn a_kanji_word_without_a_reading_leaves_the_line_to_the_online_romanization() {
        assert_eq!(read("鬱", &["鬱\t名詞,一般,*,*,*,*,*,*,*"]), None);
        // Kana it doesn't know are read as written.
        assert_eq!(read("ワンダーランド", &["ワンダーランド\t名詞,固有名詞,組織,*,*,*,*,*,*"]).as_deref(), Some("wandaarando"));
    }

    #[test]
    fn hepburn_spells_loanwords_and_syllabic_n() {
        assert_eq!(hepburn("ヴァイオリン"), "vaiorin");
        assert_eq!(hepburn("レンアイ"), "ren'ai");
        assert_eq!(hepburn("キンヨウビ"), "kin'youbi");
        assert_eq!(hepburn("パーティー"), "paatii");
        assert_eq!(hepburn("シンブン"), "shinbun");
    }

    #[test]
    fn kanji_alone_are_japanese_only_in_a_japanese_song() {
        assert_eq!(japanese_lines(None, &["夜に駆ける", "運命", "Yeah"]), [true, true, false]);
        assert_eq!(japanese_lines(Some("ja"), &["運命"]), [true]);
        assert_eq!(japanese_lines(None, &["我爱你"]), [false]);
        assert_eq!(japanese_lines(Some("zh-Hans"), &["我爱你", "君の名は"]), [false, true]);
        assert_eq!(japanese_lines(Some("en"), &["君の名は", "運命"]), [true, true]);
        assert_eq!(japanese_lines(None, &["ｷﾐ"]), [true]);
        // A line that is only partly Japanese isn't read halfway.
        assert_eq!(read("あ 안녕", &["あ\t感動詞,*,*,*,*,*,あ,ア,ア"]), None);
        // A long row of quotes is looked through, not recursed into.
        assert!(opens(&['"'; 200_000], 199_999));
    }

    #[test]
    fn the_dictionary_is_the_one_for_this_lindera() {
        // Line by line: a Windows checkout has the file with CRLF.
        let lock = include_str!("../Cargo.lock");
        let lindera = lock.split("[[package]]").find(|p| p.lines().any(|l| l.trim_end() == "name = \"lindera\""));
        let version = lindera.and_then(|p| p.lines().find_map(|l| l.trim_end().strip_prefix("version = \""))).map(|v| v.trim_end_matches('"'));
        let version = version.expect("lindera in Cargo.lock");
        assert_eq!(DICT, format!("lindera-ipadic-{version}"));
        assert!(URL.ends_with(&format!("/v{version}/lindera-ipadic-{version}.zip")));
    }

    /// Writes `assets/japanese/unidic.tsv`: the words of UniDic that IPADIC has no reading
    /// for, from `lex.csv` of unidic-mecab-2.1.2_src.zip (clrd.ninjal.ac.jp/unidic_archive)
    /// and the IPADIC folder the app downloads:
    /// `UNIDIC_LEX=…/lex.csv IPADIC=…/lindera-ipadic-7.4.2 cargo test --locked write_unidic -- --ignored`
    #[test]
    #[ignore = "needs UniDic's source and IPADIC"]
    fn write_unidic() {
        let lex = std::fs::read_to_string(std::env::var("UNIDIC_LEX").expect("UNIDIC_LEX")).unwrap();
        let ipadic = lindera::dictionary::load_fs_dictionary(Path::new(&std::env::var("IPADIC").expect("IPADIC"))).unwrap();
        let reader = Reader(Segmenter::new(Mode::Normal, ipadic, None));
        let unreadable = |s: &str| {
            let mut tokens = reader.0.segment(Cow::Borrowed(s)).unwrap();
            tokens.iter_mut().any(|t| {
                let surface = t.surface.to_string();
                Word::new(&surface, &t.details()).unread()
            })
        };
        let mut best: std::collections::BTreeMap<(&str, bool), (i32, String, String)> = std::collections::BTreeMap::new();
        let mut checked: std::collections::HashMap<&str, bool> = std::collections::HashMap::new();
        for row in lex.lines().filter(|l| !l.starts_with('"')) {
            let f: Vec<&str> = row.split(',').collect();
            let [surface, _, _, cost, pos, sub, _, _, conj, form, lemma_reading, _, _, pron, ..] = f[..] else { continue };
            // Today's words: no classical inflections, old kana or names.
            let classical = conj.starts_with("文語") || form.starts_with("已然形") || form.starts_with("ク語法") || surface.contains(['ゐ', 'ゑ', 'ヰ', 'ヱ']);
            let kind = match (pos, sub) {
                (_, "固有名詞") => continue,
                ("名詞", _) => "n",
                ("代名詞", _) => "r",
                ("形状詞", _) => "a",
                ("動詞", _) => "v",
                ("形容詞", _) => "j",
                ("副詞", _) => "d",
                ("接尾辞", _) => "s",
                ("接頭辞", _) => "p",
                ("感動詞", _) => "i",
                ("接続詞", _) => "c",
                ("連体詞", _) => "t",
                _ => continue,
            };
            let form = match form.split('-').collect::<Vec<_>>()[..] {
                _ if !matches!(kind, "v" | "j") => "",
                ["未然形", ..] => "0",
                ["連用形", "一般" | "省略" | "ニ" | "融合"] => "1",
                ["連用形", ..] => "t",
                ["終止形" | "連体形" | "意志推量形", ..] => "b",
                ["仮定形", ..] => "k",
                ["命令形", ..] => "m",
                ["語幹", ..] => "g",
                _ => "",
            };
            let reading = spelled(pron, lemma_reading);
            let Ok(cost) = cost.parse::<i32>() else { continue };
            if classical || !surface.chars().any(is_kanji) || reading.is_empty() || !reading.chars().all(|c| matches!(c as u32, 0x30A1..=0x30FA | 0x30FC)) {
                continue;
            }
            // The most usual reading of a spelling, the one UniDic finds cheapest; and as a
            // prefix, which reads differently before a word (仄 is ソク, 仄暗い ほのぐらい).
            let key = (surface, kind == "p");
            if best.get(&key).is_none_or(|b| cost < b.0) && *checked.entry(surface).or_insert_with(|| unreadable(surface)) {
                best.insert(key, (cost, reading, format!("{kind}{form}")));
            }
        }
        let mut out = String::from(
            "# Words IPADIC has no reading for, from UniDic (unidic-mecab 2.1.2, BSD license, see\n\
             # LICENSE-unidic.txt), for japanese.rs. Written by japanese::tests::write_unidic.\n\
             # Spelling, reading, kind: n noun, r pronoun, a na-adjective, v verb, j adjective,\n\
             # d adverb, s suffix, p prefix, i interjection, c conjunction, t adnominal; then for\n\
             # verbs and adjectives, the form: 0 irrealis, 1 continuative, t before た,\n\
             # b dictionary, k conditional, m imperative, g stem.\n",
        );
        for ((surface, _), (_, reading, kind)) in best {
            out += &format!("{surface}\t{reading}\t{kind}\n");
        }
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/japanese/unidic.tsv"), out).unwrap();
    }

    /// UniDic's pronunciation (トーキョー) spelled the way the reading is written (トウキョウ),
    /// after its dictionary form's reading where they agree; a long sound past that, in an
    /// ending, as ウ after o and イ after e (ワラオー is ワラオウ).
    fn spelled(pron: &str, lemma_reading: &str) -> String {
        let lemma: Vec<char> = lemma_reading.chars().collect();
        let mut out = String::new();
        let mut apart = false;
        for (k, p) in pron.chars().enumerate() {
            match lemma.get(k).copied().filter(|_| !apart) {
                Some(l) if l == p => out.push(p),
                Some(l) if p == 'ー' && matches!(l, 'ア' | 'イ' | 'ウ' | 'エ' | 'オ') => out.push(l),
                _ => {
                    apart = true;
                    let vowel = hepburn(&out).chars().last();
                    out.push(match (p, vowel) {
                        ('ー', Some('o' | 'u')) => 'ウ',
                        ('ー', Some('e' | 'i')) => 'イ',
                        ('ー', Some('a')) => 'ア',
                        _ => p,
                    });
                }
            }
        }
        out
    }
}
