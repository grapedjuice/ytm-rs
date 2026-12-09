const { execFileSync } = require('node:child_process');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const { load } = require('js-yaml');
const { Minimatch } = require('minimatch');

const root = resolve(__dirname, '../..');
const config = readFileSync(resolve(root, '.github/labeler.yml'), 'utf8');
const hubs = new Set(Array.from(config.matchAll(/^# hub: (src\/\S+)$/gm), ([, path]) => path));
const areas = Object.entries(load(config))
  .filter(([label]) => label.startsWith('area: '))
  .flatMap(([, rules]) => rules.flatMap(rule => rule['changed-files']))
  .flatMap(rule => rule['any-glob-to-any-file'] ?? [])
  .map(glob => new Minimatch(glob, { dot: true, platform: 'linux' }));

const files = execFileSync('git', ['ls-files', '-z', '--', 'src/'], { cwd: root, encoding: 'utf8' })
  .split('\0')
  .filter(Boolean);
for (const path of files) {
  const mapped = areas.some(area => area.match(path));
  if (!mapped && !hubs.has(path)) {
    console.error(`${path}: add an area glob or a hub entry to .github/labeler.yml.`);
    process.exitCode = 1;
  } else if (mapped && hubs.has(path)) {
    console.error(`${path}: a hub file also matches an area glob in .github/labeler.yml.`);
    process.exitCode = 1;
  }
}
if (!process.exitCode) {
  console.log(`Checked area coverage for ${files.length} files under src/.`);
}
