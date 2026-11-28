import test from 'node:test';
import assert from 'node:assert/strict';
import { findActiveLyricIndex, formatTimeSec, parseDurationText, parseLrc } from './lyrics-parser';

test('parseLrc parses line-level timestamps and computes end times', () => {
  const lrc = `[ar:Artist]\n[00:10.50]First line\n[00:15.00]Second line\n[00:20.25]Third line`;
  const lines = parseLrc(lrc);
  assert.equal(lines.length, 3);
  assert.equal(lines[0].startMs, 10500);
  assert.equal(lines[0].endMs, 15000);
  assert.equal(lines[1].text, 'Second line');
});

test('parseLrc parses word-level karaoke timestamps', () => {
  const lrc = `[00:05.00]<00:05.00>Hello <00:05.50>world <00:06.20>today`;
  const lines = parseLrc(lrc);
  assert.equal(lines.length, 1);
  assert.equal(lines[0].text, 'Hello world today');
  assert.equal(lines[0].words?.length, 3);
  assert.equal(lines[0].words?.[1].startMs, 5500);
});

test('findActiveLyricIndex respects playback position and timing offset', () => {
  const lines = parseLrc(`[00:10.00]A\n[00:20.00]B\n[00:30.00]C`);
  assert.equal(findActiveLyricIndex(lines, 5000, 0), -1);
  assert.equal(findActiveLyricIndex(lines, 12000, 0), 0);
  assert.equal(findActiveLyricIndex(lines, 19500, 1000), 1);
  assert.equal(findActiveLyricIndex(lines, 35000, 0), 2);
});

test('formatTimeSec and parseDurationText handle durations accurately', () => {
  assert.equal(formatTimeSec(0), '0:00');
  assert.equal(formatTimeSec(175), '2:55');
  assert.equal(parseDurationText('4:12'), 252);
  assert.equal(parseDurationText('1:02:03'), 3723);
});
