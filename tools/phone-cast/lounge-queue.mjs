import { randomUUID } from 'node:crypto';

const LOUNGE = 'https://www.youtube.com/api/lounge';
const TIMEOUT = 6000;
const validQueueId = id => typeof id === 'string' && /^RQ[A-Za-z0-9_-]+$/.test(id);
// Helper screens that only publish queues; their traffic isn't the phone's.
export const brokerSessions = new WeakSet();

// Publish with a separate, unadvertised receiver. It has no phone or player, so
// writing the server queue cannot affect who is casting or what is playing.
export function createQueueBroker(Session, BindParams, client, parseIncoming) {
  const screenName = `ytm-rs queue ${randomUUID()}`;
  let token;
  let session;
  let ready;
  const updateToken = BindParams.prototype.updateWithLoungeToken;
  BindParams.prototype.updateWithLoungeToken = function (value) {
    const result = updateToken.call(this, value);
    if (this.name === screenName) token = this.loungeIdToken;
    return result;
  };

  async function start() {
    const noop = () => {};
    const screen = new Session({
      client, screenName, screenApp: 'ytcr', brand: 'Generic', model: 'SmartTV',
      logger: { info: noop, debug: noop, warn: noop, error: noop },
      dataStore: null,
    });
    session = screen;
    brokerSessions.add(screen);
    screen.on('terminate', () => {
      if (session === screen) {
        session = undefined;
        token = undefined;
        ready = undefined;
      }
    });
    await screen.begin();
    return new LoungeQueuePublisher(screen, parseIncoming, () => token);
  }

  return {
    async setQueue(queue) {
      ready ??= start().catch(error => {
        ready = undefined;
        throw error;
      });
      return (await ready).setQueue(queue);
    },
    async close() {
      BindParams.prototype.updateWithLoungeToken = updateToken;
      await session?.end();
    },
  };
}

// A saved playlist ID or a list of track IDs is not enough for the phone's
// Up Next view. The Lounge assigns an RQ ID to a sender's setPlaylist request.
export class LoungeQueuePublisher {
  #session;
  #parseIncoming;
  #getToken;
  #deviceId = randomUUID();
  #pending;
  #last;
  #tail = Promise.resolve();

  constructor(session, parseIncoming, getToken) {
    this.#session = session;
    this.#parseIncoming = parseIncoming;
    this.#getToken = getToken;
    session.prependListener('messages', messages => {
      const pending = this.#pending;
      const index = pending ? messages.findIndex(message => {
        const payload = message.payload;
        return message.name === 'setPlaylist' && validQueueId(payload?.listId)
          && payload.videoIds === pending.videoIds && payload.videoId === pending.videoId
          && Number(payload.currentIndex) === pending.index;
      }) : -1;
      if (pending && index === -1 && process.env.PHONE_CAST_DEBUG === '1') {
        for (const { name, payload } of messages) {
          if (name !== 'setPlaylist') continue;
          const echoed = typeof payload?.videoIds === 'string' ? payload.videoIds.split(',') : [];
          const sent = pending.videoIds.split(',');
          const known = new Set(echoed);
          console.log(`[phone-cast] queue echo did not match: list ${validQueueId(payload?.listId) ? 'RQ' : 'other'}, `
            + `${echoed.length} echoed vs ${sent.length} sent, ${sent.filter(id => !known.has(id)).length} missing, `
            + `same order ${payload?.videoIds === pending.videoIds}, same song ${payload?.videoId === pending.videoId}, `
            + `index ${payload?.currentIndex} vs ${pending.index}`);
        }
      }
      // This is our own queue update reflected back to the receiver. Let ytm-rs
      // keep playing at its current position instead of treating it as Play.
      if (index !== -1) pending.resolve(messages.splice(index, 1)[0].payload.listId);
      if (messages.some(message => message.name === 'setPlaylist' || message.name === 'updatePlaylist')) {
        this.#last = undefined;
      }
    });
  }

  setQueue(queue) {
    if (this.#last?.videoIds === queue.videoIds) return this.#last.result;
    const result = this.#tail.then(() => this.#publish(queue));
    const entry = { videoIds: queue.videoIds, result };
    this.#last = entry;
    this.#tail = result.catch(() => {
      if (this.#last === entry) this.#last = undefined;
    });
    return result;
  }

  async #publish({ videoIds, videoId, currentIndex, currentTime }) {
    const token = this.#getToken();
    if (!token) throw Error('No token for the Cast queue session');

    const theme = this.#session.client.theme;
    const query = { VER: '8', CVER: '1', loungeIdToken: token, theme };
    const bind = await post('/bc/bind', {
      app: 'youtube-desktop', device: 'REMOTE_CONTROL', id: this.#deviceId,
      name: 'ytm-rs', capabilities: 'que,mus', theme,
    }, { ...query, RID: '1' });
    const events = this.#parseIncoming(await bind.text());
    const sid = events.find(event => event.name === 'c')?.payload?.[0];
    const sessionId = events.find(event => event.name === 'S')?.payload;
    if (!sid || typeof sessionId !== 'string') throw Error('Could not bind the Cast queue session');

    let deadline;
    const echoedQueue = new Promise((resolve, reject) => {
      this.#pending = { videoIds, videoId, index: currentIndex, resolve };
      deadline = setTimeout(() => reject(Error('No queue ID returned by YouTube')), TIMEOUT);
    });
    try {
      const request = post('/bc/bind', {
        count: '1', ofs: '0', req0__sc: 'setPlaylist', req0_videoId: videoId, req0_videoIds: videoIds,
        req0_currentIndex: currentIndex, req0_currentTime: Math.floor(currentTime), req0_audioOnly: 'true',
      }, { ...query, RID: '2', SID: sid, gsessionid: sessionId }).then(response => response.text());
      const [listId] = await Promise.all([echoedQueue, request]);
      return listId;
    } finally {
      clearTimeout(deadline);
      this.#pending = undefined;
      // The phone remains paired to the screen; close just the desktop's helper connection.
      void post('/bc/bind', {
        ui: '', TYPE: 'terminate', clientDisconnectReason: 'MDX_SESSION_DISCONNECT_REASON_DISCONNECTED_BY_USER',
      }, { ...query, RID: '3', SID: sid, gsessionid: sessionId }).catch(() => {});
    }
  }
}

async function post(path, body, query = {}) {
  const url = new URL(LOUNGE + path);
  url.search = new URLSearchParams(query);
  const response = await fetch(url, {
    method: 'POST', body: new URLSearchParams(body), signal: AbortSignal.timeout(TIMEOUT),
  });
  if (!response.ok) throw Error(`Cast queue request failed (HTTP ${response.status})`);
  return response;
}
