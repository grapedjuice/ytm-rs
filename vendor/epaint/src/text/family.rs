use alloc::collections::BTreeMap;

use crate::text::{
    FontFamily,
    face_store::{FaceStore, FontFaceKey},
    font_provider::FontProviders,
};

/// Index of a [`Family`] in `FontsImpl`.
///
/// Cheaper to pass around and look up than a [`FontFamily`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct FamilyKey(pub(crate) usize);

/// The fallback chain of one [`FontFamily`], and the caches for resolving chars against it.
///
/// This is the only place that decides which face renders a given char:
/// first the fonts the [`FontProviders`] install up front (the configured fonts),
/// then fonts they discover on demand, then the `.notdef` glyph ("tofu") of the primary face.
#[derive(Debug)]
pub(crate) struct Family {
    name: FontFamily,

    /// Faces in priority order: the primary first, then the fallbacks.
    ///
    /// Configured fonts first, then any discovered by the [`FontProviders`].
    chain: Vec<FontFaceKey>,

    /// Cache: `char → which face in the fallback chain owns this char`.
    ///
    /// Location-independent (fallback choice depends only on charmap support,
    /// not on variation coordinates).
    face_cache: ahash::HashMap<char, FontFaceKey>,

    /// ytm-rs: like [`Self::face_cache`], for clusters with emoji presentation
    /// (see [`Self::resolve_cluster`]).
    emoji_cache: ahash::HashMap<char, FontFaceKey>,

    /// Lazily calculated: every supported char, and the names of the faces that have it.
    characters: Option<BTreeMap<char, Vec<String>>>,
}

impl Family {
    /// Install the fonts the providers want for `name` up front, in provider order.
    pub fn new(name: &FontFamily, faces: &mut FaceStore, providers: &FontProviders) -> Self {
        let mut chain: Vec<FontFaceKey> = Vec::new();
        for insert in providers.fonts_for_family(name) {
            match faces.install(&insert.name, &insert.data) {
                Ok(key) => {
                    if !chain.contains(&key) {
                        chain.push(key);
                    }
                }
                Err(err) => {
                    panic!("Error parsing {:?} TTF/OTF font file: {err}", insert.name);
                }
            }
        }
        if chain.is_empty() {
            if cfg!(feature = "default_fonts") {
                log::error!("No font provider has any font for FontFamily::{name:?}");
            } else {
                log::error!(
                    "No font provider has any font for FontFamily::{name:?}. \
                     No text will be visible. \
                     Enable the `default_fonts` feature of `epaint`/`egui` to bundle fonts, \
                     or install a `FontProvider` of your own."
                );
            }
        }

        Self {
            name: name.clone(),
            chain,
            face_cache: Default::default(),
            emoji_cache: Default::default(),
            characters: None,
        }
    }

    #[inline]
    pub fn name(&self) -> &FontFamily {
        &self.name
    }

    /// The primary face, if any.
    #[inline]
    pub fn primary(&self) -> Option<FontFaceKey> {
        self.chain.first().copied()
    }

    /// Find which face in the fallback chain owns `c`.
    ///
    /// Location-independent: fallback choice depends only on charmap support.
    /// Asks the [`FontProviders`] when no face has `c`,
    /// and falls back to the primary face (whose `.notdef` glyph we then render)
    /// when they have no font for it either.
    #[inline]
    pub fn resolve(
        &mut self,
        faces: &mut FaceStore,
        providers: &mut FontProviders,
        c: char,
    ) -> FontFaceKey {
        let mut utf8 = [0_u8; 4];
        let cluster = c.encode_utf8(&mut utf8);
        self.resolve_cluster(faces, providers, cluster)
    }

    /// Like [`Self::resolve`] for the first char of `cluster`,
    /// but lets the [`FontProviders`] see the whole grapheme cluster.
    ///
    /// ytm-rs: a cluster with emoji presentation (😀, ❤️, 👍🏽, 👨‍👩‍👧, 1️⃣) goes to the first face
    /// that draws its first char as a color emoji, wherever that face is in the chain.
    /// Text symbols (♥, ▶, ✔) keep the normal order, so a color emoji font placed
    /// last does not take them over from the text fonts.
    #[inline]
    pub fn resolve_cluster(
        &mut self,
        faces: &mut FaceStore,
        providers: &mut FontProviders,
        cluster: &str,
    ) -> FontFaceKey {
        let Some(base_char) = cluster.chars().next() else {
            return self.notdef_face();
        };
        if crate::text::has_emoji_presentation(cluster) {
            if let Some(font_key) = self.emoji_cache.get(&base_char) {
                return *font_key;
            }
            return self.resolve_emoji_slow(faces, providers, cluster, base_char);
        }
        self.resolve_text(faces, providers, cluster, base_char)
    }

    #[inline]
    fn resolve_text(
        &mut self,
        faces: &mut FaceStore,
        providers: &mut FontProviders,
        cluster: &str,
        base_char: char,
    ) -> FontFaceKey {
        if let Some(font_key) = self.face_cache.get(&base_char) {
            return *font_key;
        }
        self.resolve_slow(faces, providers, cluster, base_char)
    }

    #[cold]
    fn resolve_slow(
        &mut self,
        faces: &mut FaceStore,
        providers: &mut FontProviders,
        cluster: &str,
        c: char,
    ) -> FontFaceKey {
        let font_key = self
            // All the installed fonts, i.e. the configured ones
            // and then the ones we have already discovered…
            .find_face_for_char(c, faces)
            // …and if none of them has the char, ask the providers for a new font:
            .or_else(|| self.discover(faces, providers, cluster))
            // No font has the char, so we will render the `.notdef` glyph ("tofu"):
            .unwrap_or_else(|| {
                log::debug!(
                    "No font for {c:?} (U+{:04X}) in {:?}: rendering the tofu glyph instead",
                    c as u32,
                    self.name
                );
                self.notdef_face()
            });
        self.face_cache.insert(c, font_key);
        font_key
    }

    /// ytm-rs: the first face that draws `c` as a color emoji, else the normal fallback.
    #[cold]
    fn resolve_emoji_slow(
        &mut self,
        faces: &mut FaceStore,
        providers: &mut FontProviders,
        cluster: &str,
        c: char,
    ) -> FontFaceKey {
        let color = self.chain.iter().copied().find(|&key| {
            faces
                .get_mut(key)
                .is_some_and(|face| face.has_color_emoji_char(c))
        });
        let font_key =
            color.unwrap_or_else(|| self.resolve_text(faces, providers, cluster, c));
        self.emoji_cache.insert(c, font_key);
        font_key
    }

    /// The face whose `.notdef` glyph ("tofu") we render for chars no face has.
    #[inline]
    fn notdef_face(&self) -> FontFaceKey {
        self.primary().unwrap_or(FontFaceKey::INVALID)
    }

    /// Ask the providers for a new font with the first char of `cluster`, and append it to the chain.
    fn discover(
        &mut self,
        faces: &mut FaceStore,
        providers: &mut FontProviders,
        cluster: &str,
    ) -> Option<FontFaceKey> {
        let key = providers.discover(faces, &self.name, cluster)?;
        if !self.chain.contains(&key) {
            self.chain.push(key);
            self.characters = None;
        }
        Some(key)
    }

    /// The first face in the whole chain whose charmap supports `c`.
    fn find_face_for_char(&self, c: char, faces: &mut FaceStore) -> Option<FontFaceKey> {
        Self::find_face_for_char_in(&self.chain, c, faces)
    }

    /// The first of `chain` whose charmap supports `c`.
    ///
    /// ytm-rs: and that can draw it, so a bitmap-only emoji font that maps `c`
    /// but has no bitmap for it does not hide the fonts after it.
    ///
    /// Does not touch [`Self::face_cache`].
    fn find_face_for_char_in(
        chain: &[FontFaceKey],
        c: char,
        faces: &mut FaceStore,
    ) -> Option<FontFaceKey> {
        chain.iter().copied().find(|&key| {
            faces
                .get_mut(key)
                .is_some_and(|face| face.can_draw_char(c))
        })
    }

    /// The names of the faces in the fallback chain, in priority order.
    pub fn face_names(&self, faces: &FaceStore) -> Vec<String> {
        self.chain
            .iter()
            .filter_map(|key| faces.get(*key))
            .map(|face| face.name().to_owned())
            .collect()
    }

    /// All supported characters, and in which faces they are available.
    pub fn characters(&mut self, faces: &FaceStore) -> &BTreeMap<char, Vec<String>> {
        self.characters.get_or_insert_with(|| {
            let mut characters: BTreeMap<char, Vec<String>> = Default::default();
            for key in &self.chain {
                let Some(face) = faces.get(*key) else {
                    continue;
                };
                for chr in face.characters() {
                    characters
                        .entry(chr)
                        .or_default()
                        .push(face.name().to_owned());
                }
            }
            characters
        })
    }
}

/// ytm-rs: which face draws emoji and text symbols. The fonts are made by `test_fonts/make.py`.
#[cfg(all(test, feature = "color_fonts"))]
mod emoji_tests {
    use alloc::sync::Arc;

    use super::*;
    use crate::text::{FontData, TextOptions};

    struct Setup {
        faces: FaceStore,
        providers: FontProviders,
    }

    impl Setup {
        fn new() -> Self {
            Self {
                faces: FaceStore::new(TextOptions::default()),
                providers: FontProviders::new(Vec::new()),
            }
        }

        fn install(&mut self, name: &str, bytes: &'static [u8]) -> FontFaceKey {
            self.faces
                .install(name, &FontData::from_static(bytes))
                .unwrap()
        }

        fn family(&self, chain: &[FontFaceKey]) -> Family {
            Family {
                name: FontFamily::Proportional,
                chain: chain.to_vec(),
                face_cache: Default::default(),
                emoji_cache: Default::default(),
                characters: None,
            }
        }

        fn resolve(&mut self, family: &mut Family, cluster: &str) -> FontFaceKey {
            family.resolve_cluster(&mut self.faces, &mut self.providers, cluster)
        }
    }

    const TEXT: &[u8] = include_bytes!("test_fonts/text.ttf");
    const COLOR: &[u8] = include_bytes!("test_fonts/color.ttf");
    const MAPPED: &[u8] = include_bytes!("test_fonts/mapped.ttf");

    #[test]
    fn emoji_go_to_the_color_font_and_text_symbols_do_not() {
        let mut s = Setup::new();
        let text = s.install("text", TEXT);
        let color = s.install("color", COLOR);
        let mut family = s.family(&[text, color]);

        // Asked for twice, so the answers from the caches are checked too.
        for _ in 0..2 {
            assert_eq!(s.resolve(&mut family, "😀"), color);
            assert_eq!(s.resolve(&mut family, "♥\u{FE0F}"), color);
            assert_eq!(s.resolve(&mut family, "1\u{FE0F}\u{20E3}"), color);
            assert_eq!(s.resolve(&mut family, "♥"), text);
            assert_eq!(s.resolve(&mut family, "1"), text);
            assert_eq!(s.resolve(&mut family, "😀\u{FE0E}"), text);
        }
    }

    #[test]
    fn emoji_without_a_color_font_use_the_normal_order() {
        let mut s = Setup::new();
        let text = s.install("text", TEXT);
        let mut family = s.family(&[text]);
        assert_eq!(s.resolve(&mut family, "😀"), text);
        assert_eq!(s.resolve(&mut family, "♥\u{FE0F}"), text);
    }

    #[test]
    fn a_font_that_maps_a_char_it_cannot_draw_is_skipped() {
        let mut s = Setup::new();
        let mapped = s.install("mapped", MAPPED);
        let text = s.install("text", TEXT);
        let mut family = s.family(&[mapped, text]);
        assert_eq!(s.resolve(&mut family, "♥"), text);
        assert_eq!(s.resolve(&mut family, "😀"), text);
    }
}
