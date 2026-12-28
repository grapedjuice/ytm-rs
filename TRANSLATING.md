# Translating Aeri

Thanks for helping! The app's own text (its buttons, menus, settings and notices) lives in `locales/`, one folder per language. English, in `locales/en-US/`, is the source.

The desktop interface has catalogs for Settings, navigation, playback, dialogs, comments,
Listen together, Spotify transfer, and other app messages.

## How to translate

1. Copy `locales/en-US/` to a folder named after your language, for example `locales/pt-BR/`, `locales/es-ES/` or `locales/id-ID/`. If the folder is already there, open it.
2. In `app.ftl`, set `language-name` to your language's name in itself (`Português`, `Español`, `Bahasa Indonesia`).
3. Translate the text after each `=`. Leave the id before it (`settings-keep-on-top`) as it is.
4. Open a pull request. One file at a time is fine.

A browser-based way to translate, with no Git needed, is coming.

## What the files look like

```
settings-keep-on-top = Keep on top
settings-keep-on-top-desc = The mini player stays above other windows.

likes-removed = { $count ->
    [one] Removed { $count } like
   *[other] Removed { $count } likes
}
```

- Lines starting with `#` are notes for you; they don't need translating.
- `{ $count }`, `{ $name }` and the like are filled in by the app. Keep them as they are; you can move them anywhere in the sentence.
- Lines with `[one]` and `*[other]` pick a wording by number. Give the forms your language uses: Indonesian needs only `*[other]`; Arabic uses `[zero]`, `[one]`, `[two]`, `[few]`, `[many]` and `*[other]`. Keep the `*` on the last one. The [Fluent guide](https://projectfluent.org/fluent/guide/selectors.html) has more.
- Anything you haven't translated yet shows in English, so a partly done language still works.

## Catching up an existing translation

The app gains text all the time, so a finished language falls behind. To list what yours lacks, run this in the repository's folder, with your language's folder name. It needs [Node](https://nodejs.org) 22 or later, but not Rust:

```
node .github/scripts/translations.cjs zh-TW
```

Each missing message is shown in English under the file it belongs in, ready to paste there and translate. Without a language, the command shows how much of the app every language covers. That table is also in the summary of each [Tests run](https://github.com/grapedjuice/aeri/actions/workflows/tests.yml) on GitHub, and **Settings › General › Language** shows the percent beside each language.

This finds missing messages, not English text that was reworded after you translated it. To see what was added or reworded since a date, such as when you last worked on your language:

```
git log -p --since=2026-12-01 -- locales/en-US
```

Lines starting with `-` are the old text, and lines starting with `+` the new.

## Tips

- Keep it short. Buttons and row titles have limited room, so a shorter word that means the same thing is better.
- Use the words your language's other apps use for things like "queue", "playlist" and "shuffle".
- Song titles, artist names and YouTube Music's shelves ("Quick picks") come from YouTube Music, not the app, so you won't find them here.

## Trying your translation

You need [Rust](https://rustup.rs) to build the app from source:

```
cargo run
```

Then pick your language in **Settings › General › Language** and restart. `LANGUAGES` in `src/i18n.rs` sets the order in both the interface and lyrics language pickers. Each entry pairs a catalog locale with the lyrics translation service's language code.

`cargo test i18n` checks that every file reads correctly.

To check the app has room for longer text, start it with `YTM_PSEUDO_LOCALE=1`: every translated message shows stretched and bracketed, like `[Ķééƥ ŏñ ţŏƥ ~~~~]`. Text still in plain English isn't translatable yet; text cut off has too little room. Both are worth an issue.
