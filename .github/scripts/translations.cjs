// How much of the app each language covers, and what one of them still lacks.
//   node .github/scripts/translations.cjs          every language, as a Markdown table
//   node .github/scripts/translations.cjs zh-TW    the messages that language lacks, in English
// The app works out the same percent in build.rs, for Settings: keep the two in step.

const { existsSync, readdirSync, readFileSync } = require('node:fs');
const { join, resolve } = require('node:path');

const SOURCE = 'en-US';
const locales = resolve(__dirname, '../../locales');

// A language's messages, id to { file, text }, with `text` as written in the file.
function messages(lang) {
  const found = new Map();
  for (const file of readdirSync(join(locales, lang)).filter(name => name.endsWith('.ftl')).sort()) {
    let lines = null;
    for (const line of readFileSync(join(locales, lang, file), 'utf8').split(/\r?\n/)) {
      const id = line.match(/^([A-Za-z][\w-]*) *=/)?.[1];
      if (id) {
        lines = [line];
        found.set(id, { file, lines });
      } else if (/^[#-]/.test(line)) {
        lines = null;
      } else {
        // The rest of a message is indented, but the brace that closes it needn't be.
        lines?.push(line);
      }
    }
  }
  return new Map([...found].map(([id, { file, lines }]) => [id, { file, text: lines.join('\n').trimEnd() }]));
}

const english = messages(SOURCE);

function progress(lang) {
  const own = messages(lang);
  const missing = [...english.keys()].filter(id => !own.has(id));
  return {
    lang,
    name: own.get('language-name')?.text.replace(/^[^=]*=/, '').trim() ?? '',
    missing,
    extra: [...own.keys()].filter(id => !english.has(id)),
    // Rounded down, so 100 is only ever a complete language.
    percent: Math.floor((english.size - missing.length) * 100 / english.size),
  };
}

function table(langs) {
  const all = langs.map(progress).sort((a, b) => a.missing.length - b.missing.length || (a.lang < b.lang ? -1 : 1));
  console.log('| Language | Name | Translated | Missing |');
  console.log('| --- | --- | ---: | ---: |');
  for (const { lang, name, percent, missing } of all) {
    console.log(`| ${lang} | ${name} | ${percent}% | ${missing.length} |`);
  }
  console.log(`\nOut of ${english.size} messages in English. \`node .github/scripts/translations.cjs <language>\` lists what one lacks.`);
  for (const { lang, extra } of all.filter(({ extra }) => extra.length)) {
    console.log(`\n${lang} has messages English no longer has: ${extra.map(id => `\`${id}\``).join(', ')}`);
  }
}

function details(lang) {
  const { name, percent, missing, extra } = progress(lang);
  console.log(`${lang} (${name}): ${percent}% translated, ${missing.length ? `${missing.length} of ${english.size} messages missing` : 'nothing missing'}.`);
  // Headings are comments, so a whole group can be pasted as it is.
  for (const [file, ids] of Map.groupBy(missing, id => english.get(id).file)) {
    const whole = existsSync(join(locales, lang, file)) ? '' : ' (the whole file is missing)';
    console.log(`\n# locales/${lang}/${file}: ${ids.length} missing${whole}\n`);
    for (const id of ids) {
      console.log(english.get(id).text);
    }
  }
  if (extra.length) {
    console.log(`\nNo longer in English, so these can go: ${extra.join(', ')}`);
  }
}

const langs = readdirSync(locales, { withFileTypes: true })
  .filter(entry => entry.isDirectory() && entry.name !== SOURCE)
  .map(entry => entry.name)
  .sort();
const [lang] = process.argv.slice(2);
if (!lang) {
  table(langs);
} else if (langs.includes(lang)) {
  details(lang);
} else {
  console.error(`"${lang}" isn't a translation in locales/. They are: ${langs.join(', ')}`);
  process.exitCode = 1;
}
