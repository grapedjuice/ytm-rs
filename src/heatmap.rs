//! YouTube's "Most replayed" graph: how often each part of a video is watched again,
//! drawn over the seek bar. Only youtube.com's own web client gets it (YouTube Music's
//! `next` never carries it), for uploads with enough views: popular songs and music
//! videos have it, songs with a few thousand plays don't. The same answer holds the
//! video's public like count, read alongside so it costs no other request.

use serde_json::{Value, json};

const YOUTUBE: &str = "https://www.youtube.com";
const VERSION: &str = "2.20251120.01.00";

/// A song's replay graph, reshaped to show its highlights (see [`shape`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Heatmap {
    /// Evenly spaced along the video, 0 to 1.
    pub points: Vec<f32>,
    /// The video's length the points span, in seconds.
    pub secs: f32,
    /// Where the part replayed most stands out, as a fraction of the way through: `None`
    /// when nothing does (a song people play through end to end).
    pub peak: Option<f32>,
}

impl Heatmap {
    /// Whether it was made for a cut of this length (in seconds). Another upload's
    /// graph (a longer music video for the song, say) would mark the wrong parts.
    pub fn fits(&self, secs: f32) -> bool {
        (self.secs - secs).abs() <= (secs * 0.05).max(5.0)
    }

    /// Its height `t` of the way along (0 to 1): a monotone cubic through the points, so
    /// the curve is smooth without rising above or dipping below them in between.
    pub fn at(&self, t: f32) -> f32 {
        let p = &self.points;
        let n = p.len();
        if n < 2 {
            return p.first().copied().unwrap_or(0.0);
        }
        // Each point sits in the middle of its stretch of the video.
        let x = (t.clamp(0.0, 1.0) * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let i = (x as usize).min(n - 2);
        let u = x - i as f32;
        let slope = |k: usize| {
            let (a, b) = (p[k.saturating_sub(1)], p[(k + 1).min(n - 1)]);
            let (l, r) = (p[k] - a, b - p[k]);
            // Flat at a turn, so it doesn't overshoot (Fritsch–Carlson).
            if l * r <= 0.0 { 0.0 } else { 2.0 * l * r / (l + r) }
        };
        let (y0, y1, m0, m1) = (p[i], p[i + 1], slope(i), slope(i + 1));
        let (u2, u3) = (u * u, u * u * u);
        let y = (2.0 * u3 - 3.0 * u2 + 1.0) * y0 + (u3 - 2.0 * u2 + u) * m0 + (-2.0 * u3 + 3.0 * u2) * y1 + (u3 - u2) * m1;
        y.clamp(0.0, 1.0)
    }
}

/// What youtube.com's watch page says about a video, from one `next` answer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WatchInfo {
    /// `None` when YouTube has no replay graph for it.
    pub heatmap: Option<Heatmap>,
    /// `None` when they're hidden or the like button isn't there.
    pub likes: Option<u64>,
}

/// `video_id`'s replay graph and like count. Asked signed out, as a visitor to
/// youtube.com, so looking it up leaves no trace on the account.
pub async fn fetch(http: &reqwest::Client, video_id: &str) -> anyhow::Result<WatchInfo> {
    let en = crate::locale::ENGLISH;
    let body = json!({
        "context": {"client": {"clientName": "WEB", "clientVersion": VERSION, "hl": en.hl, "gl": en.gl}},
        "videoId": video_id,
    });
    let v: Value = http
        .post(format!("{YOUTUBE}/youtubei/v1/next?prettyPrint=false"))
        .header("User-Agent", crate::webmusic::UA)
        .header("Origin", YOUTUBE)
        .header("Referer", format!("{YOUTUBE}/"))
        .header("X-YouTube-Client-Name", "1")
        .header("X-YouTube-Client-Version", VERSION)
        .timeout(std::time::Duration::from_secs(15))
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    Ok(WatchInfo { heatmap: parse(&v), likes: likes(&v) })
}

/// The like count on the watch page's like button. Its spoken text has the exact number
/// ("like this video along with 6,950,622 other people", in English as asked), and none
/// at all with no likes; its label is the short form ("6.9M", "0"), or just "Like" when
/// the uploader hides the count.
fn likes(v: &Value) -> Option<u64> {
    let button = &find(v, "segmentedLikeDislikeButtonViewModel")?["likeButtonViewModel"]["likeButtonViewModel"]["toggleButtonViewModel"]
        ["toggleButtonViewModel"]["defaultButtonViewModel"]["buttonViewModel"];
    let exact = button["accessibilityText"].as_str().and_then(|s| {
        let digits: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || *c == ',').filter(char::is_ascii_digit).collect();
        digits.parse().ok()
    });
    exact.or_else(|| crate::ytm::count(button["title"].as_str()?))
}

/// The first value under `key`, anywhere in `v`.
fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|v| find(v, key))),
        Value::Array(a) => a.iter().find_map(|v| find(v, key)),
        _ => None,
    }
}

/// The graph in a `next` response: `macroMarkersListEntity` among its entity updates.
fn parse(v: &Value) -> Option<Heatmap> {
    let mutations = v["frameworkUpdates"]["entityBatchUpdate"]["mutations"].as_array()?;
    let list = mutations.iter().map(|m| &m["payload"]["macroMarkersListEntity"]["markersList"]).find(|l| l["markerType"] == "MARKER_TYPE_HEATMAP")?;
    let num = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()));
    let markers = list["markers"].as_array()?;
    let raw: Vec<f32> = markers.iter().map(|m| num(&m["intensityScoreNormalized"]).unwrap_or(0.0) as f32).collect();
    let end_ms = markers.last().and_then(|m| Some(num(&m["startMillis"])? + num(&m["durationMillis"])?))?;
    shape(&raw, (end_ms / 1000.0) as f32)
}

/// How much of the raw graph's overall shape stays under its highlights.
const KEEP: f32 = 0.15;
/// How far a part has to stand out of the drop-off (on the raw 0-to-1 scale) to be
/// called the most replayed.
const PEAK_MIN: f32 = 0.03;

/// The raw graph mostly says how many listeners are still there: everyone starts at the
/// beginning and some leave along the way, so a song's graph slopes down from its first
/// moment, its highlights small bumps on the slope. Reshaped, those bumps are the shape:
/// the slope comes off (the best fit that never rises), and a little of it stays so a song
/// with no highlight isn't a flat line.
fn shape(raw: &[f32], secs: f32) -> Option<Heatmap> {
    let n = raw.len();
    if n < 8 || !secs.is_finite() || secs <= 0.0 || raw.iter().any(|v| !v.is_finite()) {
        return None;
    }
    // The first moments are everyone pressing play: they say nothing about the song.
    let mut y = raw.to_vec();
    let start = y[2].min(y[3]);
    y[..3].fill(start);
    // A light blur, so one stretch's noise isn't a spike.
    let y: Vec<f32> = (0..n).map(|i| (y[i.saturating_sub(1)] + 2.0 * y[i] + y[(i + 1).min(n - 1)]) / 4.0).collect();
    let base = falling_fit(&y);
    let over: Vec<f32> = y.iter().zip(&base).map(|(y, b)| y - b).collect();
    let mixed: Vec<f32> = over.iter().zip(&y).map(|(o, y)| o + KEEP * y).collect();
    let (lo, hi) = mixed.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    // A nearly flat graph stays nearly flat rather than blown up to full height.
    let span = (hi - lo).max(0.15);
    let points = mixed.iter().map(|v| (v - lo) / span).collect();
    // Not at the very end: a graph that climbs to the last moment is people letting the
    // video run into the next, not a part they came back for.
    let peak = (0..n - 4).max_by(|&a, &b| over[a].total_cmp(&over[b])).filter(|&i| over[i] >= PEAK_MIN).map(|i| (i as f32 + 0.5) / n as f32);
    Some(Heatmap { points, secs, peak })
}

/// The closest fit to `y` that never rises (pool adjacent violators).
fn falling_fit(y: &[f32]) -> Vec<f32> {
    // Each pool: its sum and how many points it holds.
    let mut pools: Vec<(f32, usize)> = Vec::with_capacity(y.len());
    for &v in y {
        pools.push((v, 1));
        while let [.., (s0, c0), (s1, c1)] = pools[..] {
            if s0 / c0 as f32 >= s1 / c1 as f32 {
                break;
            }
            pools.pop();
            *pools.last_mut().expect("two pools") = (s0 + s1, c0 + c1);
        }
    }
    pools.iter().flat_map(|&(s, c)| std::iter::repeat_n(s / c as f32, c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mr. Brightside's song version (`m2zUrruKjDQ`, 3:43) as YouTube gave it in December
    /// 2026, rounded: the slope of people leaving, the first chorus a small bump on it.
    const BRIGHTSIDE: [f32; 100] = [
        1.0, 0.7, 0.7, 0.71, 0.7, 0.69, 0.69, 0.68, 0.68, 0.69, 0.68, 0.68, 0.68, 0.68, 0.68, 0.68, 0.67, 0.65, 0.65, 0.64,
        0.64, 0.65, 0.66, 0.66, 0.68, 0.7, 0.73, 0.72, 0.71, 0.69, 0.67, 0.66, 0.64, 0.62, 0.6, 0.58, 0.56, 0.55, 0.53, 0.55,
        0.5, 0.49, 0.48, 0.49, 0.48, 0.47, 0.47, 0.46, 0.46, 0.46, 0.46, 0.45, 0.45, 0.46, 0.45, 0.45, 0.45, 0.44, 0.43, 0.43,
        0.43, 0.43, 0.43, 0.43, 0.43, 0.44, 0.45, 0.46, 0.45, 0.45, 0.44, 0.43, 0.42, 0.41, 0.43, 0.39, 0.37, 0.36, 0.35, 0.32,
        0.3, 0.29, 0.28, 0.27, 0.26, 0.25, 0.24, 0.23, 0.22, 0.21, 0.2, 0.23, 0.21, 0.16, 0.14, 0.12, 0.09, 0.06, 0.02, 0.0,
    ];

    /// Strobe's song version (`9P5gQXslrR0`, 10:35): the build to the drop at 6:40.
    const STROBE: [f32; 100] = [
        0.59, 0.43, 0.44, 0.45, 0.46, 0.46, 0.46, 0.46, 0.46, 0.47, 0.47, 0.48, 0.47, 0.48, 0.48, 0.48, 0.49, 0.49, 0.49, 0.5,
        0.5, 0.5, 0.51, 0.51, 0.52, 0.52, 0.51, 0.52, 0.52, 0.53, 0.54, 0.54, 0.54, 0.55, 0.56, 0.58, 0.6, 0.6, 0.59, 0.6,
        0.61, 0.62, 0.63, 0.63, 0.64, 0.66, 0.66, 0.68, 0.69, 0.72, 0.75, 0.78, 0.83, 0.88, 0.89, 0.9, 0.92, 0.92, 0.93, 0.94,
        0.95, 0.96, 0.99, 1.0, 0.99, 0.9, 0.84, 0.81, 0.78, 0.74, 0.71, 0.68, 0.65, 0.63, 0.6, 0.58, 0.56, 0.54, 0.52, 0.48,
        0.45, 0.43, 0.4, 0.38, 0.35, 0.33, 0.3, 0.27, 0.23, 0.21, 0.18, 0.16, 0.14, 0.13, 0.11, 0.09, 0.06, 0.04, 0.02, 0.0,
    ];

    fn response(raw: &[f32], step_ms: u64) -> Value {
        let markers: Vec<Value> = raw.iter().enumerate().map(|(i, v)| json!({"startMillis": (i as u64 * step_ms).to_string(), "durationMillis": step_ms.to_string(), "intensityScoreNormalized": v})).collect();
        json!({"frameworkUpdates": {"entityBatchUpdate": {"mutations": [
            {"payload": {"somethingElse": {}}},
            {"payload": {"macroMarkersListEntity": {"markersList": {"markerType": "MARKER_TYPE_HEATMAP", "markers": markers}}}},
        ]}}})
    }

    #[test]
    fn the_graph_is_read_with_its_length() {
        let h = parse(&response(&BRIGHTSIDE, 2230)).expect("a graph");
        assert_eq!(h.points.len(), 100);
        assert!((h.secs - 223.0).abs() < 0.01);
        assert!(h.fits(223.0) && h.fits(226.0) && !h.fits(260.0));
        assert!(h.points.iter().all(|p| (0.0..=1.0).contains(p)));
    }

    #[test]
    fn a_video_without_one_has_none() {
        assert_eq!(parse(&json!({"contents": {}})), None);
        assert_eq!(parse(&json!({"frameworkUpdates": {"entityBatchUpdate": {"mutations": [{"payload": {"macroMarkersListEntity": {"markersList": {"markerType": "MARKER_TYPE_TIMESTAMPS", "markers": []}}}}]}}})), None);
    }

    #[test]
    fn the_chorus_stands_out_of_the_slope() {
        let h = shape(&BRIGHTSIDE, 223.0).expect("a graph");
        // The bump around 0:58 is the most replayed, not the start.
        let peak = h.peak.expect("a peak");
        assert!((0.23..0.30).contains(&peak), "{peak}");
        // Reshaped, the chorus stands higher than the opening.
        assert!(h.at(0.265) > h.at(0.1), "{:?}", h.points);
    }

    #[test]
    fn the_drop_is_the_peak() {
        let h = shape(&STROBE, 635.0).expect("a graph");
        let at = h.peak.expect("a peak") * 635.0;
        assert!((380.0..420.0).contains(&at), "{at}");
    }

    #[test]
    fn a_song_played_straight_through_has_no_peak() {
        let falling: Vec<f32> = (0..100).map(|i| 1.0 - i as f32 / 100.0).collect();
        let h = shape(&falling, 200.0).expect("a graph");
        assert_eq!(h.peak, None);
    }

    #[test]
    fn a_rise_to_the_last_moment_is_no_peak() {
        let rising: Vec<f32> = (0..100).map(|i| if i < 97 { 0.3 } else { 1.0 }).collect();
        assert_eq!(shape(&rising, 200.0).expect("a graph").peak, None);
    }

    #[test]
    fn the_curve_goes_through_the_points_without_overshooting() {
        let h = Heatmap { points: vec![0.0, 0.0, 1.0, 1.0, 0.2], secs: 10.0, peak: None };
        // Through each point's middle.
        assert!((h.at(0.5) - 1.0).abs() < 1e-5);
        assert!((h.at(0.9) - 0.2).abs() < 1e-5);
        for i in 0..=100 {
            let v = h.at(i as f32 / 100.0);
            assert!((0.0..=1.0).contains(&v), "{v}");
        }
        // Flat between two equal points.
        assert!(h.at(0.15).abs() < 1e-5);
    }

    /// A `next` answer's like button, as YouTube gives it.
    fn liked(title: &str, spoken: &str) -> Value {
        let button = json!({"buttonViewModel": {"iconName": "LIKE", "title": title, "accessibilityText": spoken}});
        json!({"contents": {"twoColumnWatchNextResults": {"results": {"results": {"contents": [
            {"videoPrimaryInfoRenderer": {"videoActions": {"menuRenderer": {"topLevelButtons": [
                {"segmentedLikeDislikeButtonViewModel": {"likeButtonViewModel": {"likeButtonViewModel": {"toggleButtonViewModel": {"toggleButtonViewModel": {
                    "defaultButtonViewModel": button,
                    "toggledButtonViewModel": {"buttonViewModel": {"title": "7M", "accessibilityText": "unlike"}},
                }}}}}},
            ]}}}},
        ]}}}}})
    }

    #[test]
    fn likes_are_read_exactly() {
        // As YouTube gave them in December 2026.
        assert_eq!(likes(&liked("6.9M", "like this video along with 6,950,622 other people")), Some(6_950_622));
        assert_eq!(likes(&liked("3.8K", "like this video along with 3,872 other people")), Some(3_872));
    }

    #[test]
    fn the_short_form_stands_in_for_the_exact_number() {
        // No likes yet: the spoken text has no number.
        assert_eq!(likes(&liked("0", "like this video")), Some(0));
        assert_eq!(likes(&liked("269K", "like this video")), Some(269_000));
    }

    #[test]
    fn hidden_or_missing_likes_are_none() {
        assert_eq!(likes(&liked("Like", "like this video")), None);
        assert_eq!(likes(&json!({"contents": {}})), None);
    }

    #[test]
    fn the_graph_and_the_likes_come_from_one_answer() {
        let mut v = response(&BRIGHTSIDE, 2230);
        v["contents"] = liked("6.9M", "like this video along with 6,950,622 other people")["contents"].take();
        assert_eq!(parse(&v).expect("a graph").points.len(), 100);
        assert_eq!(likes(&v), Some(6_950_622));
        // Neither needs the other.
        assert_eq!(likes(&response(&BRIGHTSIDE, 2230)), None);
        assert_eq!(parse(&liked("0", "like this video")), None);
    }

    #[test]
    fn the_fit_never_rises() {
        let fit = falling_fit(&[1.0, 0.5, 0.8, 0.2, 0.3]);
        assert!(fit.windows(2).all(|w| w[0] >= w[1]), "{fit:?}");
        assert!((fit[1] - 0.65).abs() < 1e-6 && (fit[2] - 0.65).abs() < 1e-6);
    }
}
