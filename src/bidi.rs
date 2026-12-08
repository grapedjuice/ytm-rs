//! Right-to-left text (Arabic, Hebrew, …) in display order.
//!
//! egui shapes text a font at a time: harfrust sets the letters of an Arabic or Hebrew
//! stretch right to left, but the stretches themselves go left to right. Those scripts
//! come from a system fallback font while spaces stay in the primary one, so every word
//! is its own stretch and a sentence came out with its words reversed (#29). Here the
//! Unicode bidi algorithm puts the words in display order; each word's letters are
//! still left for harfrust to set.

use std::borrow::Cow;
use std::ops::Range;

use unicode_bidi::{Level, ParagraphBidiInfo};

/// Letters (and their marks) of the right-to-left scripts, which fonts set as one
/// right-to-left stretch.
pub fn rtl_letter(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF | 0x1E800..=0x1EFFF)
}

/// Whether the text has any right-to-left letters.
pub fn has_rtl(text: &str) -> bool {
    text.chars().any(rtl_letter)
}

/// Whether a line reads right to left: its first letter with a direction is RTL.
pub fn rtl_base(text: &str) -> bool {
    has_rtl(text) && ParagraphBidiInfo::new(text, None).paragraph_level.is_rtl()
}

/// Brackets and the like swap in right-to-left text.
fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        c => c,
    }
}

/// `text` in display order, for egui to lay out left to right. Text without RTL letters
/// is returned as it is. Each line (`\n`) is ordered on its own.
pub fn visual(text: &str) -> Cow<'_, str> {
    if !has_rtl(text) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(text.split('\n').map(|l| visual_pieces(l, rtl_base(l)).concat()).collect::<Vec<_>>().join("\n"))
}

/// A layout job showing `text` in display order. Each RTL word is a section of its own:
/// egui shapes sections apart, so the font sets each word's letters right to left and
/// nothing else, whichever fonts the words and spaces come from. (Given the reordered
/// text in one piece, a font holding both the letters and the spaces would turn the
/// whole sentence around again.)
pub fn job(text: &str, font: egui::FontId, color: egui::Color32) -> egui::text::LayoutJob {
    job_based(text, font, color, None)
}

/// [`job`], with every line read right to left (`Some(true)`) or left to right
/// (`Some(false)`) whatever it starts with: the interface's own sentences go its
/// language's way, and a wrapped paragraph's rows go the paragraph's. `None`: each
/// line by its first letter with a direction.
pub fn job_based(text: &str, font: egui::FontId, color: egui::Color32, base: Option<bool>) -> egui::text::LayoutJob {
    use egui::epaint::text::{ByteIndex, LayoutSection};
    let mut job = egui::text::LayoutJob::default();
    let format = egui::TextFormat::simple(font, color);
    // Pushed directly: `LayoutJob::append` merges sections that share a format.
    let push = |job: &mut egui::text::LayoutJob, s: &str| {
        let start = job.text.len();
        job.text.push_str(s);
        job.sections.push(LayoutSection { leading_space: 0.0, byte_range: ByteIndex(start)..ByteIndex(job.text.len()), format: format.clone() });
    };
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            push(&mut job, "\n");
        }
        for piece in visual_pieces(line, base.unwrap_or_else(|| rtl_base(line))) {
            push(&mut job, &piece);
        }
    }
    job
}

/// What separates the parts of a line the interface puts together: "artists • 73M plays",
/// "Album • 2023 • artist".
const PARTS: &str = " \u{2022} ";

/// The isolates (LRI, RLI, FSI, PDI). Put in only by [`isolated_parts`] and never shown:
/// egui would draw them as boxes.
fn isolate_mark(c: char) -> bool {
    matches!(c, '\u{2066}'..='\u{2069}')
}

/// `line`, read right to left, with each of its parts ([`PARTS`]) set apart as an isolate
/// read its own way, as Fluent would set apart a placeable: the parts then go from the
/// right one after another, whatever they're written in. Without that a Latin name
/// followed by a number ("Dalvin La Melodia • 73M استماع") is one left-to-right stretch,
/// and the plays come first from the right. A part goes the way of its first letter with
/// a direction, past words that start with a digit ("73M"): those are numbers; with none,
/// the line's way. A "…" it was cut short with is the line's own, not its last part's: at
/// its end, on the left. And where each byte of `line` went (one more for its end).
fn isolated_parts(line: &str) -> (String, Vec<usize>) {
    let mut out = String::with_capacity(line.len() + 16);
    let mut map = Vec::with_capacity(line.len() + 1);
    let (line, cut) = match line.strip_suffix('…') {
        Some(rest) => (rest, true),
        None => (line, false),
    };
    for (i, part) in line.split(PARTS).enumerate() {
        if i > 0 {
            map.extend((0..PARTS.len()).map(|b| out.len() + b));
            out.push_str(PARTS);
        }
        let word_rtl = part.split(' ').filter(|w| !w.starts_with(|c: char| c.is_ascii_digit())).find_map(|w| {
            w.chars().find_map(|c| match unicode_bidi::bidi_class(c) {
                unicode_bidi::BidiClass::L => Some(false),
                unicode_bidi::BidiClass::R | unicode_bidi::BidiClass::AL => Some(true),
                _ => None,
            })
        });
        out.push(if word_rtl.unwrap_or(true) { '\u{2067}' } else { '\u{2066}' });
        map.extend((0..part.len()).map(|b| out.len() + b));
        out.push_str(part);
        out.push('\u{2069}');
    }
    if cut {
        map.extend((0..'…'.len_utf8()).map(|b| out.len() + b));
        out.push('…');
    }
    map.push(out.len());
    (out, map)
}

/// [`job`] for a line the interface put together from parts ([`PARTS`]), in a right-to-
/// left interface: the first part at the right, then the next one left of it, and so on,
/// each part read its own way (see [`isolated_parts`]).
pub fn joined_job(line: &str, font: egui::FontId, color: egui::Color32) -> egui::text::LayoutJob {
    use egui::epaint::text::{ByteIndex, LayoutSection};
    let mut job = egui::text::LayoutJob::default();
    let format = egui::TextFormat::simple(font, color);
    for piece in placed_pieces(&isolated_parts(line).0, true) {
        let start = job.text.len();
        job.text.push_str(&piece.text);
        job.sections.push(LayoutSection { leading_space: 0.0, byte_range: ByteIndex(start)..ByteIndex(job.text.len()), format: format.clone() });
    }
    job
}

/// [`visual_spans`] for [`joined_job`]: where the bytes `range` of `line` are in it.
pub fn joined_spans(line: &str, range: Range<usize>) -> Vec<Range<usize>> {
    let (marked, map) = isolated_parts(line);
    visual_spans(&marked, true, map[range.start]..map[range.end])
}

/// A line in display order, in pieces: whole left-to-right runs, single RTL words (or
/// stretches of RTL letters), and single other characters between them. `rtl`: the
/// line reads right to left.
fn visual_pieces(line: &str, rtl: bool) -> Vec<String> {
    placed_pieces(line, rtl).into_iter().map(|p| p.text).collect()
}

/// A piece of [`visual_pieces`] and the bytes of the line it shows.
struct Piece {
    text: String,
    from: Range<usize>,
    /// A left-to-right run: its bytes are the line's, in the same order.
    ltr: bool,
}

/// [`visual_pieces`], each with where in the line it comes from.
fn placed_pieces(line: &str, rtl: bool) -> Vec<Piece> {
    let marked = line.contains(isolate_mark);
    if !has_rtl(line) && !marked {
        return vec![Piece { text: line.to_owned(), from: 0..line.len(), ltr: true }];
    }
    let info = ParagraphBidiInfo::new(line, Some(if rtl { Level::rtl() } else { Level::ltr() }));
    let (levels, runs) = info.visual_runs(0..line.len());
    let mut out = Vec::new();
    for run in runs {
        let text = &line[run.clone()];
        if !levels[run.start].is_rtl() {
            // In pieces between the isolates, which aren't shown.
            let mut from = run.start;
            for (i, c) in text.char_indices().filter(|&(_, c)| isolate_mark(c)).chain([(text.len(), ' ')]) {
                let to = run.start + i;
                if to > from {
                    out.push(Piece { text: line[from..to].to_owned(), from: from..to, ltr: true });
                }
                from = to + c.len_utf8();
            }
            continue;
        }
        // Right to left: the pieces in reverse, where a piece is a stretch of RTL
        // letters (which the font sets right to left itself) or one other character.
        let at = |r: Range<usize>| run.start + r.start..run.start + r.end;
        let mut pieces = Vec::new();
        let mut start: Option<usize> = None;
        for (i, c) in text.char_indices() {
            if rtl_letter(c) {
                start.get_or_insert(i);
                continue;
            }
            if let Some(s) = start.take() {
                pieces.push(Piece { text: text[s..i].to_owned(), from: at(s..i), ltr: false });
            }
            if isolate_mark(c) {
                continue;
            }
            pieces.push(Piece { text: mirror(c).to_string(), from: at(i..i + c.len_utf8()), ltr: false });
        }
        if let Some(s) = start {
            pieces.push(Piece { text: text[s..].to_owned(), from: at(s..text.len()), ltr: false });
        }
        out.extend(pieces.into_iter().rev());
    }
    out
}

/// Where the bytes `range` of `line` are once it's in display order, as [`job_based`]
/// lays it out read right to left (`rtl`) or not: byte ranges of the reordered line,
/// from the left. A stretch of RTL letters counts whole (the font sets its letters
/// together); part of a left-to-right run can be on its own.
pub fn visual_spans(line: &str, rtl: bool, range: Range<usize>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut at = 0;
    for p in placed_pieces(line, rtl) {
        let (s, e) = (range.start.max(p.from.start), range.end.min(p.from.end));
        if s < e {
            let shown = if p.ltr { at + s - p.from.start..at + e - p.from.start } else { at..at + p.text.len() };
            match out.last_mut() {
                Some(last) if last.end == shown.start => last.end = shown.end,
                _ => out.push(shown),
            }
        }
        at += p.text.len();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ltr_text_is_untouched() {
        assert!(matches!(visual("Hello (world)"), Cow::Borrowed(_)));
    }

    #[test]
    fn rtl_words_go_right_to_left() {
        // Each word keeps its letters in logical order (the font sets them); the words swap.
        assert_eq!(visual("שלום עולם"), "עולם שלום");
        assert_eq!(visual("مرحبا بالعالم"), "بالعالم مرحبا");
        // Punctuation at the end of an RTL sentence lands on the left.
        assert_eq!(visual("שלום עולם."), ".עולם שלום");
    }

    #[test]
    fn numbers_and_latin_stay_left_to_right() {
        assert_eq!(visual("שיר 123"), "123 שיר");
        assert_eq!(visual("אני אוהב Taylor Swift"), "Taylor Swift אוהב אני");
        // A Latin title with an RTL word inside keeps its order around it.
        assert_eq!(visual("Song (שלום עולם) remix"), "Song (עולם שלום) remix");
    }

    #[test]
    fn brackets_mirror_in_rtl() {
        assert_eq!(visual("(שלום)"), "(שלום)");
        assert!(rtl_base("שלום world"));
        assert!(!rtl_base("hello שלום"));
    }

    fn display(text: &str, rtl: bool) -> String {
        job_based(text, egui::FontId::default(), egui::Color32::WHITE, Some(rtl)).text
    }

    #[test]
    fn a_right_to_left_sentence_starting_in_latin_can_still_read_right_to_left() {
        let line = "256 kbps بدلاً من 128.";
        // Started by a Latin name, the line reads left to right on its own: the name on
        // the left, the stop on the right…
        let ltr = display(line, false);
        assert!(ltr.starts_with("256 kbps") && ltr.ends_with('.'), "{ltr}");
        // …but in a right-to-left interface, the name goes right and the stop left (with
        // the number and unit each read right to left too: "kbps 256").
        let rtl = display(line, true);
        assert!(rtl.starts_with('.') && rtl.ends_with("kbps 256"), "{rtl}");
        assert_eq!(display("الصق الرمز في ListenBrainz", true), "ListenBrainz في الرمز الصق");
    }

    fn joined(line: &str) -> String {
        joined_job(line, egui::FontId::default(), egui::Color32::WHITE).text
    }

    #[test]
    fn a_song_line_read_right_to_left_has_its_artist_at_the_right() {
        // "artists • 73M plays" in Arabic: the artist at the right, then •, then the
        // number and the word, the number on the word's right. (By the bidi algorithm
        // alone the Latin name and the number are one stretch, and the plays come first.)
        let line = "Dalvin La Melodia • 73M استماع";
        assert_eq!(display(line, true), "استماع Dalvin La Melodia • 73M");
        assert_eq!(joined(line), "استماع 73M • Dalvin La Melodia");
        assert_eq!(joined("עומר אדם • 1.2M השמעות"), "השמעות 1.2M • אדם עומר");
        assert_eq!(joined("Single • Kanye West"), "Kanye West • Single");
        assert_eq!(joined("ألبوم • 2023 • Adele"), "Adele • 2023 • ألبوم");
        assert_eq!(joined("50 Cent, Eminem • 3M استماع"), "استماع 3M • 50 Cent, Eminem");
        // Cut short at its end, the "…" is at the left, where the cut is.
        assert_eq!(joined("Dalvin La Melodia • 73M است…"), "…است 73M • Dalvin La Melodia");
        assert_eq!(joined("Dalvin La Melodia • 73…"), "…73 • Dalvin La Melodia");
        assert_eq!(joined("Dalvin La Melodia…"), "…Dalvin La Melodia");
        assert_eq!(joined("عمرو دياب • Single…"), "…Single • دياب عمرو");
        // One part is as it would be on its own.
        assert_eq!(joined("Adele"), "Adele");
        assert_eq!(joined("عمرو دياب"), "دياب عمرو");
    }

    #[test]
    fn spans_follow_the_reordering() {
        let line = "Dalvin La Melodia • 73M استماع";
        let shown = joined(line);
        let spans = joined_spans(line, 0.."Dalvin La Melodia".len());
        assert_eq!(spans.len(), 1);
        assert_eq!(&shown[spans[0].clone()], "Dalvin La Melodia");
        assert!(shown.ends_with("Dalvin La Melodia"), "{shown}");
        // An artist called M is the first M of the line, not the one of "1M".
        let line = "M • 1M استماع";
        let shown = joined(line);
        assert_eq!(joined_spans(line, 0..1), vec![shown.len() - 1..shown.len()]);
        // An Arabic name is its words, in display order.
        let line = "عمرو دياب • 5M استماع";
        let shown = joined(line);
        let spans = joined_spans(line, 0.."عمرو دياب".len());
        assert_eq!(spans.len(), 1);
        assert_eq!(&shown[spans[0].clone()], "دياب عمرو");
        assert!(shown.ends_with("دياب عمرو"), "{shown}");
        // Two Latin artists, each where it is.
        let line = "Adele, Sia • 3M استماع";
        let shown = joined(line);
        assert_eq!(&shown[joined_spans(line, 7..10)[0].clone()], "Sia");
        assert_eq!(&shown[joined_spans(line, 0..5)[0].clone()], "Adele");
        // Text without RTL letters isn't reordered in a line read its own way.
        assert_eq!(visual_spans("Adele • Hello", false, 10..15), vec![10..15]);
    }
}
