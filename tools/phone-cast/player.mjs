import { once } from 'node:events';
import WebSocket from 'ws';
import { Constants, Player, PlaylistRequestHandler } from 'yt-cast-receiver';
import { brokerSessions, createQueueBroker } from './lounge-queue.mjs';

const { IDLE, PLAYING, PAUSED } = Constants.PLAYER_STATUSES;
const LIMIT = 200;
// The phone answers a new queue with its own version (reordered, with its own
// autoplay songs) within a few seconds. A phone edit that soon after is unlikely.
const ECHO_WINDOW_MS = 8000;
// Phone queue messages that react to the desktop's queue rather than edit it.
export const phoneEchoes = new WeakSet();
// On connecting, the phone sends its last-known queue and song as setPlaylist.
const CONNECT_WINDOW_MS = 10000;
const validId = id => typeof id === 'string' && /^[A-Za-z0-9_-]{11}$/.test(id);

function listType(listId) {
  if (!listId) return 'none';
  for (const prefix of ['RQ', 'RD', 'PL', 'OLAK5uy_', 'UU', 'LM']) {
    if (listId.startsWith(prefix)) return prefix;
  }
  return 'other';
}

const QUEUE_MESSAGES = new Set(['nowPlaying', 'playlistModified', 'setPlaylist', 'updatePlaylist']);

// How an incoming queue relates to the one last sent to the phone, as counts only.
export function compareQueues(incoming, sent) {
  if (typeof incoming !== 'string' || typeof sent !== 'string') return 'no queue sent yet';
  const a = incoming.split(',');
  const b = sent.split(',');
  let prefix = 0;
  while (prefix < a.length && a[prefix] === b[prefix]) prefix++;
  const known = new Set(b);
  const shared = a.filter(id => known.has(id)).length;
  return `prefix ${prefix}/${b.length} same, ${shared}/${a.length} known`;
}

export function summarizeBatch(batch) {
  return batch.map(message => {
    if (!QUEUE_MESSAGES.has(message.name)) return message.name;
    const { listId, videoIds, currentIndex } = message.payload ?? {};
    const items = typeof videoIds === 'string' && videoIds ? videoIds.split(',').length : 0;
    return `${message.name}(list=${listType(listId)}, items=${items}, index=${currentIndex ?? null})`;
  }).join(', ');
}

const debug = process.env.PHONE_CAST_DEBUG === '1'
  ? message => console.log(`[phone-cast] ${message}`)
  : () => {};

// Per phone session: what it was last told, so a queue is announced only when it changes.
function sessionState(states, session) {
  let state = states.get(session);
  if (!state) {
    state = {
      announced: undefined, // [listId, videoIds] last sent as playlistModified
      lastSent: undefined, // { listId, videoIds, at } of that announcement
      reasserted: undefined, // videoIds already re-sent once after an echo
      exact: undefined, // { videoIds, listId } of the last published queue
      revision: 0, // newer sends make an older queue publication stale
      videoId: undefined, // song in the last nowPlaying
    };
    states.set(session, state);
  }
  return state;
}

// Version 2.1.0 only notifies the sender that the selected song changed. Receivers
// announce replacement queues separately, before the now-playing message.
export async function installPlaylistNotifications(publisherOverride) {
  const entry = import.meta.resolve('yt-cast-receiver');
  const [{ default: Message }, { default: Session }, { default: BindParams }] = await Promise.all([
    import(new URL('./lib/app/Message.js', entry)),
    import(new URL('./lib/app/Session.js', entry)),
    import(new URL('./lib/app/BindParams.js', entry)),
  ]);
  const publisher = publisherOverride ?? createQueueBroker(Session, BindParams, Constants.CLIENTS.YTMUSIC, Message.parseIncoming);
  const NowPlaying = Message.NowPlaying;
  const emit = Session.prototype.emit;
  const send = Session.prototype.sendMessage;
  const states = new WeakMap();

  Message.NowPlaying = class extends NowPlaying {
    constructor(aid, state) {
      super(aid, state);
      if (state?.queue.current) {
        this.videoIds = state.queue.videoIds.join(',');
        this.synchronizedId = state.queue.synchronizedId;
      }
    }
  };

  Session.prototype.emit = function (event, ...args) {
    if (event === 'messages' && !brokerSessions.has(this) && Array.isArray(args[0])) {
      const state = sessionState(states, this);
      const incoming = args[0].filter(message => !['noop', 'c', 'S'].includes(message.name));
      const sent = state.lastSent;
      for (const message of incoming) {
        if (message.name !== 'updatePlaylist' || !sent || Date.now() - sent.at > ECHO_WINDOW_MS) continue;
        if (message.payload?.videoIds === sent.videoIds) continue;
        phoneEchoes.add(message);
        // Show the phone the desktop's queue again, once per desktop queue, so
        // the two can't keep answering each other.
        if (state.reasserted !== sent.videoIds) {
          state.reasserted = sent.videoIds;
          state.announced = undefined;
        }
      }
      if (incoming.length > 0) {
        const detail = incoming
          .filter(message => message.name === 'setPlaylist' || message.name === 'updatePlaylist')
          .map(message => `${message.name} ${message.payload?.listId === sent?.listId ? 'same' : 'other'} list, `
            + `${compareQueues(message.payload?.videoIds, sent?.videoIds)}${phoneEchoes.has(message) ? ', echo: ignored' : ''}`);
        debug(`received: ${summarizeBatch(incoming)}${detail.length ? ` [${detail.join('; ')}]` : ''}`);
      }
    }
    return emit.call(this, event, ...args);
  };

  Session.prototype.sendMessage = async function (messages, defer) {
    let batch = Array.isArray(messages) ? messages : [messages];
    const playing = batch.find(message => message.name === 'nowPlaying' && message.videoIds);
    if (!playing) return send.call(this, messages, defer);
    const state = sessionState(states, this);
    const revision = ++state.revision;
    const cached = state.exact;
    let listId = playing.synchronizedId ?? (cached?.videoIds === playing.videoIds ? cached.listId : null);
    if (!listId) {
      const songChanged = state.videoId !== playing.payload.videoId;
      const { listId: _listId, currentIndex: _currentIndex, ...stateOnly } = playing.payload;
      // A stale list or index here would make the phone load that list instead.
      const immediate = songChanged
        ? batch.map(message => message === playing ? new Message(playing.AID, 'nowPlaying', stateOnly) : message)
        : batch.filter(message => message !== playing);
      if (immediate.length > 0) {
        if (songChanged) state.videoId = playing.payload.videoId;
        // Queue publication can take a few round trips. Playback state and the
        // command reply go out immediately, even if the queue can't be published.
        debug(`send(immediate): ${summarizeBatch(immediate)}`);
        await send.call(this, immediate, defer);
      }
      try {
        listId = await publisher.setQueue({ ...playing.payload, videoIds: playing.videoIds });
      } catch (error) {
        console.error('The phone could not get an exact Cast queue:', error.message);
        return;
      }
      state.exact = { videoIds: playing.videoIds, listId };
      if (state.revision !== revision) return;
      messages = Object.assign(new Message(null, 'nowPlaying', { ...playing.payload, listId }), {
        videoIds: playing.videoIds,
      });
      batch = [messages];
    }
    if (state.revision !== revision) return;
    state.videoId = playing.payload.videoId;
    playing.payload.listId = listId;

    const outgoing = [];
    let changed;
    for (const message of batch) {
      if (message.name === 'nowPlaying' && typeof message.videoIds === 'string') {
        const { videoIds } = message;
        const { videoId, currentIndex } = message.payload;
        const signature = JSON.stringify([listId, videoIds]);
        if ((changed ?? state.announced) !== signature) {
          changed = signature;
          outgoing.push(new Message(message.AID, 'playlistModified', {
            listId, videoIds, firstVideoId: videoIds.split(',', 1)[0], videoId, currentIndex,
          }));
        }
      }
      outgoing.push(message);
    }
    if (!changed) {
      debug(`send(cached): ${summarizeBatch(batch)}`);
      return send.call(this, messages, defer);
    }
    state.announced = changed;
    state.lastSent = { listId, videoIds: playing.videoIds, at: Date.now() };
    debug(`send(exact): ${summarizeBatch(outgoing)}`);
    return send.call(this, outgoing, defer).catch(error => {
      if (state.announced === changed) state.announced = undefined;
      throw error;
    });
  };

  return () => {
    Message.NowPlaying = NowPlaying;
    Session.prototype.emit = emit;
    Session.prototype.sendMessage = send;
    return publisher.close?.();
  };
}

// ytm-rs already has the previous and next song. The receiver library needs neighboring
// IDs for incoming phone commands, but doesn't need to resolve them through YouTube.
export class PlaylistNeighbors extends PlaylistRequestHandler {
  async getPreviousNextVideos(target, playlist) {
    const index = target.context?.index ?? playlist.videoIds.indexOf(target.id);
    const at = index => {
      const id = playlist.videoIds[index];
      return id ? { id, client: target.client, context: { playlistId: playlist.id, index } } : null;
    };
    return { previous: at(index - 1), next: at(index + 1) };
  }
}

export class DesktopPlayer extends Player {
  #socket;
  #snapshot;
  #phonePlay;
  #connectedAt;

  constructor(socket) {
    super();
    this.#socket = socket;
    const update = this.queue.updateByMessage.bind(this.queue);
    this.queue.updateByMessage = async (message, client) => {
      if (message.name === 'setPlaylist' && this.#connectedAt) {
        const connecting = Date.now() - this.#connectedAt <= CONNECT_WINDOW_MS;
        this.#connectedAt = undefined;
        // Joining shouldn't restart what the desktop is playing. Leaving the queue
        // as it was makes the library answer with the desktop's state instead.
        if (connecting && this.#snapshot?.video_id) {
          debug('ignored the phone\'s queue on connect; kept desktop playback');
          return;
        }
      }
      // Keep the library's copy in step with the phone; the desktop queue stays as it is.
      if (phoneEchoes.has(message)) return update(message, client);
      const previousId = this.queue.current?.id;
      const previousIndex = this.queue.current?.context?.index;
      await update(message, client);
      const current = this.queue.current;
      const edit = message.name === 'updatePlaylist' ||
        current?.id === previousId && current?.context?.index === previousIndex;
      if (edit && current && current.id === this.#snapshot?.video_id) {
        const queue = this.#selectedQueue(current);
        if (queue) {
          debug(`phone ${message.name} -> desktop update_queue(items=${queue.ids.length}, index=${queue.index})`);
          this.#send('update_queue', queue);
        }
      }
    };
  }

  // Call when a phone connects; its first setPlaylist then doesn't take over playback.
  senderConnected() {
    this.#connectedAt = Date.now();
  }

  acceptSnapshot(snapshot) {
    const previous = this.#snapshot;
    this.#snapshot = snapshot;
    const queueChanged = JSON.stringify(previous?.phone_queue) !== JSON.stringify(snapshot.phone_queue);
    if (queueChanged || previous?.video_id !== snapshot.video_id || previous?.playing !== snapshot.playing
        || previous?.autoplay !== snapshot.autoplay || previous?.repeat !== snapshot.repeat
        || previous?.volume !== snapshot.volume || Math.abs((previous?.position ?? 0) - snapshot.position) > 2) {
      this.#publish().catch(error => console.error('Could not update the phone:', error.message));
    }
  }

  async #publish() {
    if (this.#phonePlay || !this.#snapshot) return;
    const status = this.#snapshot.video_id ? (this.#snapshot.playing ? PLAYING : PAUSED) : IDLE;
    if (status === IDLE && this.#snapshot.phone_queue?.index != null) return;
    await this.notifyExternalStateChange(status);
  }

  async getState() {
    const state = await super.getState();
    if (!this.#phonePlay && this.#snapshot?.phone_queue?.index == null) {
      state.queue = { ...state.queue, id: null, videoIds: [], current: null, next: null, previous: null, autoplay: null };
      return state;
    }
    if (!this.#snapshot?.video_id || this.#phonePlay && this.#phonePlay.id !== this.#snapshot.video_id) {
      return state;
    }
    const { ids, index, playlist_id } = this.#snapshot.phone_queue ?? {};
    if (ids?.[index] !== this.#snapshot.video_id) return state;
    const phoneQueue = this.queue.videoIds;
    const sameQueue = phoneQueue.length === ids.length && ids.every((id, i) => id === phoneQueue[i]);
    const listId = playlist_id ?? (sameQueue ? this.queue.id : null);
    state.queue = {
      id: JSON.stringify([listId, ids]),
      synchronizedId: sameQueue && this.queue.id?.startsWith('RQ') ? this.queue.id : null,
      videoIds: ids,
      previous: null,
      next: null,
      autoplay: null,
      current: { id: ids[index], context: { playlistId: listId, index } },
    };
    return state;
  }

  getNavInfo() {
    const { ids, index } = this.#snapshot?.phone_queue ?? {};
    if (index == null) return super.getNavInfo();
    return {
      hasPrevious: index > 0 || this.#snapshot.position > 3,
      // At the end the desktop adds songs itself; otherwise the phone starts its own autoplay.
      hasNext: index + 1 < ids.length || this.#snapshot.repeat === 'all' || this.#snapshot.autoplay === true,
      autoplayMode: this.autoplayMode,
    };
  }

  async play(video, position, aid) {
    this.#phonePlay?.abort.abort();
    const operation = { id: video.id, abort: new AbortController() };
    this.#phonePlay = operation;
    try {
      return await super.play(video, position, aid);
    } finally {
      if (this.#phonePlay === operation) {
        this.#phonePlay = undefined;
        await this.#publish();
      }
    }
  }

  #send(cmd, value) {
    if (this.#socket.readyState !== WebSocket.OPEN) return false;
    this.#socket.send(JSON.stringify({ cmd, value }));
    return true;
  }

  #selectedQueue(video) {
    const ids = this.queue.videoIds;
    let index = video.context?.index ?? -1;
    if (ids[index] !== video.id) index = ids.indexOf(video.id);
    if (index < 0 || !ids.every(validId)) return null;
    const start = Math.max(0, index - LIMIT / 4);
    return { ids: ids.slice(start, start + LIMIT), index: index - start };
  }

  async doPlay(video, position) {
    const queue = this.#selectedQueue(video);
    if (!(queue ? this.#send('play_queue', queue) : this.#send('play_video', video.id))) return false;
    const signal = AbortSignal.any([this.#phonePlay.abort.signal, AbortSignal.timeout(20000)]);
    try {
      while (this.#snapshot?.video_id !== video.id || !this.#snapshot.playing) {
        await once(this.#socket, 'message', { signal });
      }
    } catch {
      return false;
    }
    if (position > 0) this.#send('seek', position);
    console.log('ytm-rs started the song selected on the phone.');
    return true;
  }

  async next() { return this.getNavInfo().hasNext && this.#send('next'); }
  async previous() { return this.getNavInfo().hasPrevious && this.#send('prev'); }
  async doPause() { return this.#send('pause'); }
  async doResume() { return this.#send('resume'); }
  // The receiver also stops itself during queue transitions or disconnects.
  // Only a phone Pause command should pause the desktop.
  async stop() { return true; }
  async doSeek(position) { return this.#send('seek', position); }
  async doSetVolume({ level, muted }) { return this.#send('set_volume', muted ? 0 : level / 100); }
  async doGetPosition() { return this.#snapshot?.position ?? 0; }
  async doGetDuration() { return this.#snapshot?.duration ?? 0; }
  async doGetVolume() {
    const level = Math.round((this.#snapshot?.volume ?? 1) * 100);
    return { level, muted: level === 0 };
  }
}
