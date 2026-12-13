import { once } from 'node:events';
import { writeFileSync, rmSync } from 'node:fs';
import { isIPv4 } from 'node:net';
import { networkInterfaces } from 'node:os';
import WebSocket from 'ws';
import YouTubeCastReceiver, { Constants } from 'yt-cast-receiver';
import { DesktopPlayer, PlaylistNeighbors, installPlaylistNotifications } from './player.mjs';

const address = process.argv[2];
const pairingCodeFile = process.env.YTM_CAST_TV_CODE_FILE;
const interfaces = Object.values(networkInterfaces()).flat();
if (!isIPv4(address ?? '') || !interfaces.some(entry => !entry.internal && entry.address === address)) {
  console.error('Pass the IPv4 address of the computer on the same network as your phone.');
  process.exit(1);
}

const socket = new WebSocket('ws://127.0.0.1:26540', { handshakeTimeout: 5000 });
const player = new DesktopPlayer(socket);
socket.on('message', data => player.acceptSnapshot(JSON.parse(data.toString())));
socket.on('error', error => console.error(error.message));

try {
  await once(socket, 'open');
} catch (error) {
  console.error('Open the prototype build of ytm-rs and enable its Stream Deck integration.');
  console.error(error.message);
  process.exit(1);
}

const closeQueueBroker = await installPlaylistNotifications();
const receiver = new YouTubeCastReceiver(player, {
  device: { name: 'ytm-rs Phone Cast' },
  dial: { bindToAddresses: [address], port: 47024 },
  app: {
    playlistRequestHandler: new PlaylistNeighbors(),
    // ytm-rs adds songs after the queue; telling the phone keeps it from adding its own.
    enableAutoplayOnConnect: true,
    resetPlayerOnDisconnectPolicy: Constants.RESET_PLAYER_ON_DISCONNECT_POLICIES.ALL_EXPLICITLY_DISCONNECTED,
  },
  dataStore: false,
});

receiver.on('senderConnect', () => player.senderConnected());

try {
  await receiver.start();
} catch (error) {
  console.error(error.message);
  socket.close();
  process.exitCode = 1;
}

if (!process.exitCode) {
  console.log('Select “ytm-rs Phone Cast” in YouTube Music on your phone.');
  const pairing = pairingCodeFile ? receiver.getPairingCodeRequestService() : null;
  if (pairing) {
    pairing.on('response', code => writeFileSync(pairingCodeFile, code + '\n', { mode: 0o600 }));
    pairing.on('error', error => console.error('Could not get a TV code:', error.message));
    pairing.start();
  }
  let stopping = false;
  const stop = async () => {
    if (stopping) return;
    stopping = true;
    const deadline = setTimeout(() => process.exit(0), 5000);
    deadline.unref();
    pairing?.stop();
    if (pairingCodeFile) rmSync(pairingCodeFile, { force: true });
    try {
      await Promise.all([receiver.stop(), closeQueueBroker()]);
    } catch (error) {
      console.error(error.message);
    } finally {
      socket.close();
    }
  };
  process.once('SIGINT', stop);
  process.once('SIGTERM', stop);
  socket.once('close', stop);
  if (socket.readyState !== WebSocket.OPEN) await stop();
}
