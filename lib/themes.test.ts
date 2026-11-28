import test from 'node:test';
import assert from 'node:assert/strict';
import { getAllThemes, getThemeById, parseThemeConf, resolveThemeTokens } from './themes';

test('loads all 30 ytm-rs preset themes with ytm-rs and classic first', () => {
  const all = getAllThemes();
  assert.equal(all.length, 30);
  assert.equal(all[0].id, 'ytm-rs');
  assert.equal(all[1].id, 'classic');
});

test('parseThemeConf parses wallust/pywal style config ignoring comments', () => {
  const conf = `
    # comment
    accent = #e0af68
    background = #1a1b26
    text = #c0caf5
    text-dim = #a9b1d6
    // ignored = #000000
    invalid = not-a-hex
  `;
  const parsed = parseThemeConf(conf);
  assert.equal(parsed.accent, '#e0af68');
  assert.equal(parsed.background, '#1a1b26');
  assert.equal(parsed.text, '#c0caf5');
  assert.equal(parsed.textDim, '#a9b1d6');
});

test('resolveThemeTokens handles spinning-record, material3, and light mode contrast', () => {
  const spinning = resolveThemeTokens({ themeId: 'spinning-record', colorMode: 'dark' });
  assert.equal(spinning.isSpinningVinyl, true);
  assert.equal(spinning.coverRadius, 9999);

  const m3 = resolveThemeTokens({ themeId: 'material3', colorMode: 'dark' });
  assert.equal(m3.accent, '#ffb4a9');
  assert.equal(m3.bg, '#1a1110');

  const lightClassic = resolveThemeTokens({ themeId: 'minimal', colorMode: 'light' });
  assert.equal(lightClassic.isLight, true);
  assert.notEqual(lightClassic.accent.toLowerCase(), '#ffffff');

  assert.equal(getThemeById('non-existent').id, 'ytm-rs');
});
