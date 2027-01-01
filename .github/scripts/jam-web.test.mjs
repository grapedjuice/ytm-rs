// The jam page's logic (site/jam/js), without a browser: node --test .github/scripts/jam-web.test.mjs
import assert from 'node:assert/strict';
import { test } from 'node:test';

const load = (name) => import(`../../site/jam/js/${name}.js?v=__V__`);
const { hues, palette, cover, luminance } = await load('art');
const { Follower } = await load('follow');
const { Host, atCap } = await load('host');
const { videoId } = await load('links');
const { lineAt, lyricsNames, parseLrc, pick } = await load('lyrics');
const { Playhead } = await load('player');
const { cleanState, cleanTrack, normalizeCode, wireState } = await load('protocol');
const { Clock, relayAddress } = await load('relay');

const A = 'aaaaaaaaaaa';
const B = 'bbbbbbbbbbb';
const C = 'ccccccccccc';
const song = (id) => ({ id, title: id, artists: [{ name: 'Someone', id: null }], duration: 200, thumbs: [] });

/** A player that plays by the test's clock. `delay`: how long a song or a seek takes. */
class FakePlayer {
  #state = 'unstarted';
  vid = null;
  live = false;
  duration = 200_000;
  calls = [];
  #pos = 0;
  #from = 0;
  constructor(clock, delay = 0) { Object.assign(this, { clock, delay }); }
  get state() { return this.#state === 'playing' && this.clock.now < this.#from ? 'buffering' : this.#state; }
  set state(s) { this.#state = s; }
  get position() { return this.state === 'playing' ? this.#pos + Math.max(0, this.clock.now - this.#from) : this.#pos; }
  #go(pos) { this.#pos = pos; this.#from = this.clock.now + this.delay; }
  load(vid, pos) { this.calls.push('load'); this.vid = vid; this.state = 'playing'; this.#go(pos); }
  cue(vid, pos) { this.calls.push('cue'); this.vid = vid; this.state = 'cued'; this.#pos = pos; }
  play() { this.calls.push('play'); this.#go(this.#pos); this.state = 'playing'; }
  pause() { this.calls.push('pause'); this.#pos = this.position; this.state = 'paused'; }
  stop() { this.calls.push('stop'); this.vid = null; this.state = 'cued'; }
  seek(pos) { this.calls.push('seek'); this.#go(pos); }
}

function follower(delay) {
  const clock = { now: 10_000 };
  const player = new FakePlayer(clock, delay);
  const f = new Follower(player, () => clock.now);
  const run = (ms) => { for (let t = 0; t < ms; t += 250) { clock.now += 250; f.step(); } };
  return { clock, player, f, run };
}

test('codes are read as people type them', () => {
  assert.equal(normalizeCode(' abc-234 '), 'ABC234');
  assert.equal(normalizeCode('JMAB-C234'), 'ABC234');
  for (const bad of [null, '', 'ABC23O', 'ABC2345', 'XXABC234']) assert.equal(normalizeCode(bad), null);
});

test('songs from the room are checked', () => {
  assert.equal(cleanTrack({ ...song('../../../xx') }), null);
  const thumbs = ['https://i.ytimg.com/a.jpg', 'http://i.ytimg.com/a.jpg', 'https://evilytimg.com/a.jpg', 'https://ytimg.com.evil.example/a.jpg', 'javascript:alert(1)'].map((url) => ({ url }));
  assert.deepEqual(cleanTrack({ ...song(A), thumbs }).thumbs, [{ url: 'https://i.ytimg.com/a.jpg' }]);
  assert.equal(cleanState({ queue: [song(A), song('bad')], index: 1, vid: A, pos: 0, playing: true }), null);
});

test('a state keeps who added each row, also from older hosts', () => {
  const base = { queue: [song(A), song(A)], index: 9, vid: A, pos: 0, playing: true };
  const row = { id: '1', owner: 'sam', by: 'Sam' };
  const s = cleanState({ ...base, entries: [null, row] });
  assert.deepEqual([s.index, s.entries], [1, [null, row]]);
  assert.equal(cleanState({ ...base, by: { [A]: 'Sam' } }).entries[0].by, 'Sam');
  assert.equal(cleanState(base).guest_waiting, 5);
  assert.equal(cleanState({ ...base, guest_waiting: null }).guest_waiting, null);
});

test('a state we send reads back the same', () => {
  const room = { queue: [song(A), song(B)], entries: [null, { id: '1', owner: 'sam', by: 'Sam' }], index: 1, playing: true, play_now: false, guest_waiting: 5, control: true };
  const sent = JSON.parse(JSON.stringify(wireState(room, 1234.6)));
  assert.deepEqual([sent.vid, sent.pos, sent.by, 'control' in sent], [B, 1235, { [B]: 'Sam' }, false]);
  assert.deepEqual(cleanState(sent).entries, room.entries);
});

test('the quickest ping sets the clock', () => {
  const c = new Clock();
  c.guess(5000, 1000);
  c.pong(1000, 5100, 1200);
  assert.equal(c.offset, 4000);
  c.pong(2000, 6510, 3000);
  assert.equal(c.offset, 4000);
  assert.equal(c.age(5500, 2000), 500);
  assert.equal(c.age(9000, 2000), 0);
});

test('only a local page may name another relay', () => {
  const at = (hostname) => relayAddress({ hostname, search: '?relay=ws://x' });
  assert.equal(at('localhost'), 'ws://x');
  assert.equal(at('aerimusic.app'), 'wss://jam.aerimusic.app');
});

test('a position in steps is carried forward', () => {
  const p = new Playhead();
  assert.equal(p.read(1000, true, 0), 1000);
  assert.equal(p.read(1000, true, 200), 1200);
  assert.equal(p.read(1250, true, 260), 1250);
  assert.equal(p.read(1250, false, 900), 1250);
});

test('a guest starts where the host is and stays there', () => {
  const { clock, player, f, run } = follower(400);
  f.follow({ vid: A, pos: 30_000, playing: true, at: clock.now });
  run(20_000);
  assert.equal(f.status, 'following');
  assert.ok(Math.abs(player.position - 50_000) < 350, `${player.position}`);
  assert.deepEqual(player.calls, ['load']);
});

test('a slow start is corrected, and the next song aimed better', () => {
  const { clock, player, f, run } = follower(1600);
  f.follow({ vid: A, pos: 0, playing: true, at: clock.now });
  run(30_000);
  assert.ok(Math.abs(player.position - 30_000) < 350, `${player.position}`);
  player.calls.length = 0;
  f.follow({ vid: B, pos: 0, playing: true, at: clock.now });
  run(10_000);
  assert.ok(Math.abs(player.position - 10_000) < 350);
  assert.deepEqual(player.calls, ['load']);
});

test('a seek by the host is followed, and a pause is too', () => {
  const { clock, player, f, run } = follower(0);
  f.follow({ vid: A, pos: 0, playing: true, at: clock.now });
  run(5000);
  f.follow({ vid: A, pos: 90_000, playing: true, at: clock.now });
  run(6000);
  assert.ok(Math.abs(player.position - 96_000) < 450, `${player.position}`);
  f.follow({ vid: A, pos: 96_000, playing: false, at: clock.now });
  f.playerState('paused');
  assert.deepEqual([f.status, player.state], ['paused', 'paused']);
  run(5000);
  f.follow({ vid: A, pos: 96_000, playing: true, at: clock.now });
  run(5000);
  assert.deepEqual([f.status, player.state], ['following', 'playing']);
});

test('pausing here stays here until catching up', () => {
  const { clock, player, f, run } = follower(0);
  f.follow({ vid: A, pos: 0, playing: true, at: clock.now });
  run(5000);
  player.pause();
  f.playerState('paused');
  run(10_000);
  assert.deepEqual([f.status, player.state], ['away', 'paused']);
  f.rejoin();
  f.playerState('playing');
  run(5000);
  assert.equal(f.status, 'following');
  assert.ok(Math.abs(player.position - 20_000) < 450, `${player.position}`);
});

test('the pause YouTube reports between two songs is not one of ours', () => {
  const { clock, player, f, run } = follower(0);
  f.follow({ vid: A, pos: 0, playing: true, at: clock.now });
  run(5000);
  f.follow({ vid: B, pos: 0, playing: true, at: clock.now });
  f.playerState('paused');
  f.playerState('playing');
  run(5000);
  assert.deepEqual([f.status, player.vid], ['following', B]);
});

test('a song that never loads is stuck, not blocked, and can be tried again', () => {
  const { clock, player, f, run } = follower(0);
  f.follow({ vid: A, pos: 0, playing: true, at: clock.now });
  for (let i = 0; i < 60; i++) {
    player.state = i % 2 ? 'unstarted' : 'buffering';
    f.playerState(player.state);
    assert.notEqual(f.status, 'blocked');
    run(250);
  }
  assert.equal(f.status, 'stuck');
  f.rejoin();
  f.playerState('playing');
  run(5000);
  assert.equal(f.status, 'following');
  assert.equal(player.calls.filter((c) => c === 'load').length, 2);
});

test('a song the browser blocks asks for a tap', () => {
  const { clock, player, f, run } = follower(0);
  f.follow({ vid: A, pos: 0, playing: true, at: clock.now });
  player.state = 'unstarted';
  run(6000);
  assert.equal(f.status, 'blocked');
});

test('seeks that never land (an ad) come less and less often', () => {
  const { clock, player, f, run } = follower(0);
  f.follow({ vid: A, pos: 60_000, playing: true, at: clock.now });
  Object.defineProperty(player, 'position', { get: () => 0 });
  player.calls.length = 0;
  run(30_000);
  assert.equal(f.status, 'syncing');
  assert.ok(player.calls.length <= 5, `${player.calls.length} seeks`);
});

test('a live stream is never seeked', () => {
  const { clock, player, f, run } = follower(0);
  player.live = true;
  f.follow({ vid: A, pos: 0, playing: true, at: clock.now - 50_000 });
  run(10_000);
  assert.deepEqual(player.calls, ['load']);
});

function host(queue, extra = {}) {
  const clock = { now: 0 };
  const player = new FakePlayer(clock);
  const sent = [];
  const room = { queue: queue.map(song), entries: queue.map(() => null), index: 0, playing: true, play_now: false, guest_waiting: 2, control: false, queueOpen: true, ...extra };
  const h = new Host({ room, player, relay: { send: (m) => sent.push(m) }, now: () => clock.now });
  player.load(queue[0], 0);
  h.takeOver({ vid: queue[0], playing: true }, 0);
  return { clock, player, sent, room, h, ids: () => room.queue.map((t) => t.id) };
}
const from = (who, cmd) => ({ from: who, name: who, cmd });

test('the page that becomes host keeps the music going', () => {
  const { h, sent, room, player, clock } = host([A, B]);
  assert.deepEqual([sent[0].t, sent[0].vid, sent[0].playing], ['state', A, true]);
  clock.now = 16_000;
  h.step();
  assert.deepEqual([sent[1].t, sent[1].pos], ['tick', 16_000]);
  h.playerState('ended');
  assert.deepEqual([room.index, player.vid, sent[2].vid], [1, B, B]);
  h.playerState('ended');
  assert.deepEqual([room.playing, sent.at(-1).playing], [false, false]);
});

test('guests songs go after the others people added, up to their cap', () => {
  const { h, room, ids } = host([A, B]);
  h.request(from('sam', { k: 'add', track: song(C) }), 'me');
  h.request(from('kim', { k: 'add', track: song(A) }), 'me');
  assert.deepEqual(ids(), [A, C, A, B]);
  h.request(from('sam', { k: 'next', track: song(B) }), 'me');
  assert.deepEqual(ids(), [A, B, C, A, B]);
  assert.ok(atCap(room, 'sam'));
  h.request(from('sam', { k: 'add', track: song(B) }), 'me');
  assert.equal(room.queue.length, 5);
  room.queueOpen = false;
  h.request(from('lee', { k: 'add', track: song(B) }), 'me');
  assert.equal(room.queue.length, 5);
});

test('a song plays right away only when the host lets it', () => {
  const closed = host([A, B]);
  closed.h.request(from('sam', { k: 'next', now: true, track: song(C) }), 'me');
  assert.equal(closed.player.vid, A);
  const open = host([A, B], { play_now: true });
  open.h.request(from('sam', { k: 'next', now: true, track: song(C) }), 'me');
  assert.deepEqual([open.player.vid, open.room.index], [C, 1]);
});

test('an odd request changes nothing', () => {
  const { h, room, sent } = host([A, B]);
  for (const cmd of [null, {}, { k: 'jump', index: 99 }, { k: 'jump', index: -1 }, { k: 'seek', pos: 'x' }]) h.request(from('sam', cmd), 'me');
  assert.deepEqual([room.index, sent.length], [0, 1]);
});

test('links to a video are read, others are not', () => {
  for (const link of [`https://music.youtube.com/watch?v=${A}&list=RD`, `youtu.be/${A}?si=x`, `https://www.youtube.com/shorts/${A}`, `m.youtube.com/watch?v=${A}`]) assert.equal(videoId(link), A, link);
  for (const link of ['', 'hello', 'https://music.youtube.com/playlist?list=x', `https://youtube.com.evil.example/watch?v=${A}`, 'https://youtu.be/short']) assert.equal(videoId(link), null, link);
});

test('a cover gives its colors, a grey one none', () => {
  const fill = (...rgb) => rgb.flatMap((c) => Array(512).fill([...c, 255]).flat());
  assert.equal(palette(fill([20, 20, 20], [200, 200, 200])), null);
  const [red, blue] = hues(fill([200, 30, 30], [30, 60, 180]));
  assert.ok(red.hue < 15 || red.hue > 345 || blue.hue < 15 || blue.hue > 345);
  assert.ok(Math.abs(red.hue - blue.hue) > 35);
});

test('text is readable on the colors of any cover', () => {
  const contrast = (a, b) => { const [x, y] = [luminance(a), luminance(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
  const rgb = (css) => css.match(/\d+/g).map(Number);
  // jam.css: --dim, the error text, and --glass over the backdrop.
  const texts = [[195, 190, 203], [255, 179, 186]];
  const glass = (c) => c.map((v) => v + (255 - v) * 0.08);
  for (let r = 0; r <= 255; r += 51) for (let g = 0; g <= 255; g += 51) for (let b = 0; b <= 255; b += 51) {
    const p = palette(Array(1024).fill([r, g, b, 255]).flat());
    if (!p) continue;
    for (const back of [p.one, p.two]) for (const ink of [...texts, rgb(p.accent)]) {
      const c = contrast(ink, glass(rgb(back)));
      assert.ok(c >= 4.5, `${ink} on ${back} (cover ${r},${g},${b}): ${c.toFixed(2)}`);
    }
  }
});

test('a cover is asked for at the size it shows', () => {
  const t = { id: A, thumbs: [{ url: 'https://lh3.googleusercontent.com/x=w60-h60-l90-rj', width: 60 }] };
  assert.equal(cover(t, 120), 'https://lh3.googleusercontent.com/x=w120-h120-l90-rj');
  assert.equal(cover({ id: A, thumbs: [] }, 120), `https://i.ytimg.com/vi/${A}/mqdefault.jpg`);
});

test('lyrics are looked up by the song, not its video', () => {
  const names = (title, ...artists) => Object.values(lyricsNames({ title, artists: artists.map((name) => ({ name })) }));
  assert.deepEqual(names('Hello', 'Adele'), ['Hello', 'Adele']);
  assert.deepEqual(names('Rick Astley - Never Gonna Give You Up (Official Video) (4K)', 'RickAstleyVEVO'), ['Never Gonna Give You Up', 'Rick Astley']);
  assert.deepEqual(names('Uptown Funk (feat. Bruno Mars)', 'Mark Ronson', 'Bruno Mars'), ['Uptown Funk', 'Mark Ronson']);
  assert.deepEqual(names('Levitating (Remix) | Lyric Video', 'Dua Lipa'), ['Levitating (Remix)', 'Dua Lipa']);
  assert.deepEqual(names('Stay - Official Music Video', 'X'), ['Stay', 'X']);
  assert.deepEqual(names('Ready - Set', 'Someone'), ['Ready - Set', 'Someone']);
});

test('LRC lines come in order, repeated ones each time, with long breaks only', () => {
  const lines = parseLrc('[ar:X]\n[00:30.50]Two\n[00:10.00][01:00.0]<00:10.00>One <00:10.50>more\n[00:12.00]\n[00:31.00]\n[00:33.00]Three\nno time');
  assert.deepEqual(lines, [
    { start: 0, text: '' }, { start: 10_000, text: 'One more' }, { start: 12_000, text: '' },
    { start: 30_500, text: 'Two' }, { start: 33_000, text: 'Three' }, { start: 60_000, text: 'One more' },
  ]);
  assert.equal(lineAt(lines, 10_000), 1);
  assert.equal(lineAt(lines, 9_999), 0);
  assert.equal(lineAt(lines.slice(1), 0), -1);
});

test("lyrics are the recording's own: near its length, synced first", () => {
  const hit = (duration, syncedLyrics, plainLyrics = null, instrumental = false) => ({ duration, syncedLyrics, plainLyrics, instrumental });
  const hits = [hit(200, null, 'plain'), hit(202, '[00:01.00]far'), hit(201, '[00:01.00]near'), hit(230, '[00:01.00]live'), hit(200, '[00:01.00]no', null, true)];
  assert.equal(pick(hits, 200_000).lines[0].text, 'near');
  assert.equal(pick(hits.slice(0, 1), 200_000).synced, false);
  assert.equal(pick(hits, 250_000), null);
  assert.equal(pick(null, 200_000), null);
});
