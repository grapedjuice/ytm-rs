import assert from 'node:assert/strict';
import { EventEmitter, once } from 'node:events';
import test from 'node:test';
import WebSocket from 'ws';
import { Constants } from 'yt-cast-receiver';
import { DesktopPlayer, fieldShape, installPlaylistNotifications, phoneEchoes, PlaylistNeighbors, summarizeBatch, withoutRepeats } from './player.mjs';

const a = 'aaaaaaaaaaa';
const b = 'bbbbbbbbbbb';
const c = 'ccccccccccc';
const snapshot = (ids, index) => ({
  video_id: ids[index], phone_queue: { ids, index }, position: 0, duration: 100,
  volume: 0.5, playing: true, repeat: 'off',
});

function fixture() {
  const socket = Object.assign(new EventEmitter(), {
    readyState: WebSocket.OPEN,
    send(data) { this.emit('command', JSON.parse(data)); },
  });
  const player = new DesktopPlayer(socket);
  const logger = { debug() {}, info() {}, warn() {}, error() {} };
  player.setLogger(logger);
  player.queue.setLogger(logger);
  player.queue.setRequestHandler(new PlaylistNeighbors());
  return { socket, player };
}

// Patches the receiver library for one test and undoes it afterwards. Sends are
// recorded instead of going out, and queues "publish" through setQueue.
async function hooks(t, setQueue) {
  const entry = import.meta.resolve('yt-cast-receiver');
  const { default: Message } = await import(new URL('./lib/app/Message.js', entry));
  const { default: Session } = await import(new URL('./lib/app/Session.js', entry));
  const original = Session.prototype.sendMessage;
  const sent = [];
  Session.prototype.sendMessage = async messages => {
    sent.push(messages);
    return messages;
  };
  const uninstall = await installPlaylistNotifications({ setQueue }, { settleMs: 0 });
  t.after(async () => {
    await uninstall();
    Session.prototype.sendMessage = original;
  });
  return { Message, sent, session: Object.create(Session.prototype) };
}

test('switching playlists sends now playing, then the new queue\'s contents', async t => {
  const published = [];
  const { Message, sent, session } = await hooks(t, async payload => {
    published.push(payload.videoIds);
    return 'RQverified';
  });
  const { socket, player } = fixture();
  let event = once(player, 'state');
  player.acceptSnapshot(snapshot([a, b], 0));
  await event;
  event = once(player, 'state');
  const replacement = snapshot([a, c, b], 0);
  replacement.phone_queue.playlist_id = 'PLreplacement';
  player.acceptSnapshot(replacement);
  const [{ current, previous }] = await event;
  assert.notEqual(current.queue.id, previous.queue.id);
  const nowPlaying = new Message.NowPlaying(null, current);
  const messages = await session.sendMessage(nowPlaying);
  assert.deepEqual(messages.map(message => message.name), ['nowPlaying', 'playlistModified']);
  assert.deepEqual(messages[1].payload, {
    listId: 'RQverified', videoIds: [a, c, b].join(','), firstVideoId: a, videoId: a, currentIndex: 0,
  });
  assert.equal(messages[0].payload.listId, 'RQverified');
  // The song isn't sent ahead of its queue: the first send carries both.
  assert.deepEqual(sent[0].map(message => message.name), ['nowPlaying', 'playlistModified']);
  assert.deepEqual(published, [[a, c, b].join(',')]);
  assert.equal(await session.sendMessage(nowPlaying), nowPlaying);
  event = once(player, 'state');
  player.acceptSnapshot({ ...replacement, video_id: c, phone_queue: { ...replacement.phone_queue, index: 1 } });
  const [{ current: advanced }] = await event;
  assert.equal(new Message.NowPlaying(null, advanced).payload.videoId, c);
  assert.equal((await session.sendMessage(new Message.NowPlaying(null, advanced))).name, 'nowPlaying');
  const command = once(socket, 'command');
  assert.equal(await player.next(), true);
  assert.deepEqual(await command, [{ cmd: 'next' }]);
});

test('a new queue goes out once, with its song, and moving within it sends only the position', async t => {
  const published = [];
  const { Message, sent, session } = await hooks(t, async payload => {
    published.push({ videoIds: payload.videoIds, videoId: payload.videoId, currentIndex: payload.currentIndex });
    return 'RQfirst';
  });
  const { player } = fixture();
  const first = snapshot([a, b, c], 1);
  first.phone_queue.playlist_id = 'RDTMAK5uy_example';
  let event = once(player, 'state');
  player.acceptSnapshot(first);
  const [{ current }] = await event;

  const messages = await session.sendMessage(new Message.NowPlaying(null, current));
  assert.equal(sent.length, 1);
  assert.deepEqual(sent[0].map(m => m.name), ['nowPlaying', 'playlistModified']);
  assert.equal(sent[0][0].payload.videoId, b);

  assert.deepEqual(messages.map(m => m.name), ['nowPlaying', 'playlistModified']);
  assert.equal(messages[1].payload.listId, 'RQfirst');
  assert.equal(messages[1].payload.currentIndex, 1);
  assert.equal(messages[1].payload.videoIds, [a, b, c].join(','));
  assert.equal(messages[0].payload.listId, 'RQfirst');
  assert.equal(messages[0].payload.currentIndex, 1);
  assert.deepEqual(published, [{ videoIds: [a, b, c].join(','), videoId: b, currentIndex: 1 }]);

  event = once(player, 'state');
  player.acceptSnapshot({ ...first, video_id: c, phone_queue: { ...first.phone_queue, index: 2 } });
  const [{ current: second }] = await event;
  const secondResult = await session.sendMessage(new Message.NowPlaying(null, second));
  assert.equal(secondResult.name, 'nowPlaying');
  assert.equal(secondResult.payload.listId, 'RQfirst');
  assert.equal(secondResult.payload.currentIndex, 2);
  assert.equal(published.length, 1);

  // Expanding the queue on the same song sends the new queue, and nothing before it.
  event = once(player, 'state');
  player.acceptSnapshot(snapshot([a, b, c, 'ddddddddddd'], 2));
  const [{ current: expanded }] = await event;
  const sentBeforeExpand = sent.length;
  const expandedResult = await session.sendMessage(new Message.NowPlaying(null, expanded));
  assert.equal(sent.length, sentBeforeExpand + 1);
  assert.deepEqual(expandedResult.map(m => m.name), ['nowPlaying', 'playlistModified']);
  assert.equal(expandedResult[1].payload.currentIndex, 2);
});

test('receiver stop and disconnect do not pause the desktop, but Pause does', async () => {
  const { socket, player } = fixture();
  const commands = [];
  socket.on('command', command => commands.push(command));
  const event = once(player, 'state');
  player.acceptSnapshot(snapshot([a, b], 0));
  await event;
  assert.equal(await player.stop(), true);
  assert.deepEqual(commands, []);
  assert.equal(player.status, Constants.PLAYER_STATUSES.PLAYING);
  assert.equal(await player.pause(), true);
  assert.deepEqual(commands, [{ cmd: 'pause' }]);
});

test('a phone edit sends queue order and current index without restarting the song', async () => {
  const { socket, player } = fixture();
  const client = Constants.CLIENTS.YTMUSIC;
  const event = once(player, 'state');
  player.acceptSnapshot(snapshot([a, b], 0));
  await event;
  await player.queue.updateByMessage({
    name: 'setPlaylist', payload: { listId: 'RQtest', videoIds: [a, b].join(','), videoId: a, currentIndex: '0' },
  }, client);
  const command = once(socket, 'command');
  await player.queue.updateByMessage({
    name: 'updatePlaylist', payload: { listId: 'RQtest', videoIds: [a, c, b].join(',') },
  }, client);
  assert.deepEqual(await command, [{ cmd: 'update_queue', value: { ids: [a, c, b], index: 0 } }]);
});

test('incoming queue messages are logged without track IDs', () => {
  const line = summarizeBatch([
    { name: 'setPlaylist', payload: { listId: 'RDsecret', videoIds: `${a},${b}`, currentIndex: '1', videoId: b } },
    { name: 'getNowPlaying', payload: {} },
  ]);
  assert.equal(line, 'setPlaylist(list=RD, items=2, index=1), getNowPlaying');
  assert.ok(!line.includes(a) && !line.includes('secret'));
});

test('the phone re-sending its own version of a new queue does not replace the desktop queue', async t => {
  const { Message, sent, session } = await hooks(t, async () => 'RQdesktop');
  const { socket, player } = fixture();
  const commands = [];
  socket.on('command', command => commands.push(command));
  const client = Constants.CLIENTS.YTMUSIC;
  let event = once(player, 'state');
  player.acceptSnapshot(snapshot([a, b], 0));
  const [{ current }] = await event;
  const first = await session.sendMessage(new Message.NowPlaying(null, current));
  assert.deepEqual(first.map(m => m.name), ['nowPlaying', 'playlistModified']);

  const before = sent.length;
  const echo = { name: 'updatePlaylist', payload: { listId: 'RQphone', videoIds: [c, a, b].join(',') } };
  session.emit('messages', [echo], session);
  assert.equal(sent.length, before + 1);
  assert.ok(phoneEchoes.has(echo));
  await player.queue.updateByMessage(echo, client);
  assert.deepEqual(commands, []);

  // The phone is shown the desktop's queue again, once, without waiting for
  // the library to reply (it doesn't when it has no current song).
  const again = sent.at(-1);
  assert.deepEqual(again.map(m => m.name), ['nowPlaying', 'playlistModified']);
  assert.equal(again[1].payload.videoIds, [a, b].join(','));
  const count = sent.length;
  const echo2 = { name: 'updatePlaylist', payload: { listId: 'RQphone2', videoIds: [c, a, b].join(',') } };
  session.emit('messages', [echo2], session);
  assert.equal(sent.length, count);
});

test('the last song reports a next song when desktop autoplay will add more', async () => {
  const { player } = fixture();
  const event = once(player, 'state');
  player.acceptSnapshot({ ...snapshot([a, b], 1), autoplay: true });
  await event;
  assert.equal(player.getNavInfo().hasNext, true);
  player.acceptSnapshot({ ...snapshot([a, b], 1), autoplay: false });
  assert.equal(player.getNavInfo().hasNext, false);
});

test('connecting a phone keeps what the desktop is playing', async () => {
  const { socket, player } = fixture();
  const commands = [];
  socket.on('command', command => commands.push(command));
  const client = Constants.CLIENTS.YTMUSIC;
  const event = once(player, 'state');
  player.acceptSnapshot({ ...snapshot([a, b], 1), position: 42 });
  await event;
  player.senderConnected();
  await player.queue.updateByMessage({
    name: 'setPlaylist', payload: { listId: 'RQphone', videoIds: [a, b, c].join(','), videoId: b, currentIndex: '1', currentTime: '7' },
  }, client);
  assert.equal(player.queue.current, null);
  assert.deepEqual(commands, []);
  const state = await player.getState();
  assert.equal(state.queue.current.id, b);
  assert.equal(state.position, 42);

  // A later pick on the phone is honored.
  await player.queue.updateByMessage({
    name: 'setPlaylist', payload: { listId: 'RQpick', videoIds: [a, c].join(','), videoId: c, currentIndex: '1' },
  }, client);
  assert.equal(player.queue.current.id, c);
});

test('uninstalling puts the receiver library back as it was', async () => {
  const entry = import.meta.resolve('yt-cast-receiver');
  const { default: Message } = await import(new URL('./lib/app/Message.js', entry));
  const { default: Session } = await import(new URL('./lib/app/Session.js', entry));
  const before = [Message.NowPlaying, Session.prototype.emit, Session.prototype.sendMessage];
  const uninstall = await installPlaylistNotifications({ async setQueue() { return 'RQx'; } });
  assert.notDeepEqual([Message.NowPlaying, Session.prototype.emit, Session.prototype.sendMessage], before);
  await uninstall();
  assert.deepEqual([Message.NowPlaying, Session.prototype.emit, Session.prototype.sendMessage], before);
});

test('a desktop queue with repeats reaches the phone with each song once', async () => {
  const d = 'ddddddddddd';
  // The current song (c, index 3) also appears earlier and later.
  assert.deepEqual(withoutRepeats([a, c, b, c, a, d, c], 3), { ids: [a, b, c, d], index: 2 });
  assert.deepEqual(withoutRepeats([a, b], 1), { ids: [a, b], index: 1 });

  const { player } = fixture();
  const event = once(player, 'state');
  player.acceptSnapshot(snapshot([a, b, a, c, b], 3));
  await event;
  const { queue } = await player.getState();
  assert.deepEqual(queue.videoIds, [a, b, c]);
  assert.equal(queue.current.id, c);
  assert.equal(queue.current.context.index, 2);
});

test('a queue that changes again within the settle time is published once', async t => {
  const entry = import.meta.resolve('yt-cast-receiver');
  const { default: Message } = await import(new URL('./lib/app/Message.js', entry));
  const { default: Session } = await import(new URL('./lib/app/Session.js', entry));
  const original = Session.prototype.sendMessage;
  Session.prototype.sendMessage = async messages => messages;
  const published = [];
  const uninstall = await installPlaylistNotifications({
    async setQueue(payload) { published.push(payload.videoIds); return 'RQsettled'; },
  }, { settleMs: 30 });
  t.after(async () => {
    await uninstall();
    Session.prototype.sendMessage = original;
  });
  const session = Object.create(Session.prototype);
  const { player } = fixture();
  let event = once(player, 'state');
  player.acceptSnapshot(snapshot([a], 0));
  const [{ current: brief }] = await event;
  event = once(player, 'state');
  player.acceptSnapshot(snapshot([a, b, c], 0));
  const [{ current: full }] = await event;
  const first = session.sendMessage(new Message.NowPlaying(null, brief));
  const second = session.sendMessage(new Message.NowPlaying(null, full));
  assert.equal(await first, undefined);
  assert.deepEqual((await second).map(m => m.name), ['nowPlaying', 'playlistModified']);
  assert.deepEqual(published, [[a, b, c].join(',')]);
});

test('near the end of its queue with autoplay on, the desktop takes the phone\'s autoplay songs', async t => {
  const d = 'ddddddddddd';
  const e = 'eeeeeeeeeee';
  const { Message, session } = await hooks(t, async () => 'RQshort');
  const { socket, player } = fixture();
  const commands = [];
  socket.on('command', command => commands.push(command));
  const client = Constants.CLIENTS.YTMUSIC;
  const event = once(player, 'state');
  player.acceptSnapshot({ ...snapshot([a, b, c], 0), autoplay: true });
  await session.sendMessage(new Message.NowPlaying(null, (await event)[0].current));

  // The phone's version: something earlier, our three, then its own autoplay.
  const echo = { name: 'updatePlaylist', payload: { listId: 'RQphone', videoIds: [e, a, b, c, d, e].join(',') } };
  session.emit('messages', [echo], session);
  await player.queue.updateByMessage(echo, client);
  assert.deepEqual(commands, [{ cmd: 'update_queue', value: { ids: [a, b, c, d, e], index: 0 } }]);

  // Only once for the same desktop queue.
  const again = { name: 'updatePlaylist', payload: { listId: 'RQphone2', videoIds: [a, b, c, d].join(',') } };
  session.emit('messages', [again], session);
  await player.queue.updateByMessage(again, client);
  assert.equal(commands.length, 1);
});

test('with autoplay off, the desktop keeps its own queue', async t => {
  const { Message, session } = await hooks(t, async () => 'RQkeep');
  const { socket, player } = fixture();
  const commands = [];
  socket.on('command', command => commands.push(command));
  const client = Constants.CLIENTS.YTMUSIC;
  const event = once(player, 'state');
  player.acceptSnapshot({ ...snapshot([a, b, c], 0), autoplay: false });
  await session.sendMessage(new Message.NowPlaying(null, (await event)[0].current));
  const echo = { name: 'updatePlaylist', payload: { listId: 'RQphone', videoIds: [a, b, c, 'ddddddddddd'].join(',') } };
  session.emit('messages', [echo], session);
  await player.queue.updateByMessage(echo, client);
  assert.deepEqual(commands, []);
});

test('if the queue can\'t be published, the phone still gets the new song without a stale list', async t => {
  const { Message, sent, session } = await hooks(t, async () => { throw Error('no queue ID'); });
  const { player } = fixture();
  const first = snapshot([a, b, c], 1);
  first.phone_queue.playlist_id = 'RDTMAK5uy_example';
  const event = once(player, 'state');
  player.acceptSnapshot(first);
  const [{ current }] = await event;
  const errors = [];
  const error = console.error;
  console.error = (...args) => errors.push(args);
  t.after(() => { console.error = error; });
  assert.equal(await session.sendMessage(new Message.NowPlaying(null, current)), undefined);
  assert.equal(errors.length, 1);
  const songOnly = sent.at(-1);
  assert.equal(songOnly.name, 'nowPlaying');
  assert.equal(songOnly.payload.videoId, b);
  assert.equal(songOnly.payload.listId, undefined);
  assert.equal(songOnly.payload.currentIndex, undefined);
});

test('a jumbled list from the phone is not taken as autoplay', async t => {
  const d = 'ddddddddddd';
  const e = 'eeeeeeeeeee';
  const { Message, session } = await hooks(t, async () => 'RQjumbled');
  const { socket, player } = fixture();
  const commands = [];
  socket.on('command', command => commands.push(command));
  const event = once(player, 'state');
  player.acceptSnapshot({ ...snapshot([a, b, c], 0), autoplay: true });
  await session.sendMessage(new Message.NowPlaying(null, (await event)[0].current));
  // The desktop's songs are there, but with others between them.
  const echo = { name: 'updatePlaylist', payload: { listId: 'RQphone', videoIds: [a, d, b, c, e].join(',') } };
  session.emit('messages', [echo], session);
  await player.queue.updateByMessage(echo, Constants.CLIENTS.YTMUSIC);
  assert.deepEqual(commands, []);
});

test('field logging names fields without their values', () => {
  const shape = fieldShape({ videoId: a, params: 'secretParams', ctt: 'tok', listId: 'RQx' });
  assert.equal(shape, 'ctt(3)|listId|params(12)|videoId');
  assert.ok(!shape.includes('secret') && !shape.includes(a));
});
