# Phone casting prototype

Lets the YouTube Music app on a phone cast to ytm-rs, which plays through its own output (for example a Cast speaker picked under **Play on**). The desktop's queue stays in charge: the phone shows it and can control it, but doesn't replace it on its own. Run it only on a trusted home network. While it runs, other devices on that network can see the receiver.

## Running it

1. Build with `cargo build --locked`. Quit any running ytm-rs so the prototype can open its control socket, then launch `YTM_DATA_DIR="$PWD/target/phone-cast-profile" ./target/debug/ytm-rs` from the repository root. Enable **Settings → Connections → Stream Deck**, and pick an output under **Play on** if you want one.
2. From this directory, run `npm install --package-lock=false`, then `npm start -- YOUR_LAN_IPV4`, using the computer's IPv4 address on the phone's network.
3. On the phone, tap **Cast** in YouTube Music and choose **ytm-rs Phone Cast**.
4. Press Ctrl+C in the receiver's terminal to stop it. It also stops when ytm-rs quits.

The phone finds the receiver through SSDP (UDP 1900) and connects on TCP 47024, so a firewall must allow both from the local network.

## What to expect

- **Connecting** doesn't touch what's playing: if the desktop is playing, the phone joins at the same song, position and queue.
- **A song picked on the phone** plays in ytm-rs with the phone's queue. Pause, resume, seek, volume, next and previous on the phone go to ytm-rs.
- **A song or queue change on the desktop** shows on the phone, with up to 200 songs of the queue around the current one.
- **Queue edits on the phone** (add, move, remove) reach the desktop. The phone's automatic re-send of a queue the desktop just announced is ignored, so it can't replace the desktop's queue.
- **The end of the queue:** when autoplay is on in ytm-rs, the phone is told more songs follow, so it leaves autoplay to the desktop.

## How it works

The receiver talks to ytm-rs over the local control socket (`ws://127.0.0.1:26540`): ytm-rs sends its current song and queue, and the receiver sends commands such as `play_queue`, `update_queue`, `pause` and `seek`. The phone needs a queue ID to show the desktop's queue in order. The receiver gets one by publishing the queue through a separate, unadvertised session, so it doesn't create a saved playlist or affect what the phone controls.

## Checking it

- `npm test` runs the receiver's tests.
- `PHONE_CAST_DEBUG=1 npm start -- YOUR_LAN_IPV4` logs each queue message to and from the phone, with list types and counts but no song IDs.

## Limits

- Turning autoplay on or off on the phone doesn't change it in ytm-rs.
- A queue edit made on the phone within 8 seconds of the desktop changing its queue is ignored.
