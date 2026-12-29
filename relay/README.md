# aeri‑relay

## Overview
`aeri-relay` is a standalone, zero‑knowledge WebSocket relay used by **Aeri Connect** to bridge a desktop client and a phone client when they are on different networks (different Wi‑Fi, 4G/5G, or phone hotspots). The relay only forwards signaling traffic; audio streams are never routed through it. All media is fetched directly from YouTube or other sources by each endpoint.

## Security Model
- **End‑to‑end encryption**: All Aeri Link protocol messages are encrypted between desktop and phone.
- **Pairing**: SRP‑6a (RFC 5054) with a 3072‑bit group.
- **Session keys**: Ephemeral 3072‑bit Diffie‑Hellman exchange, keys derived with HKDF‑SHA512, providing forward secrecy.
- **Message protection**: ChaCha20‑Poly1305 AEAD encrypts every binary frame.
- The relay never sees plaintext audio or media URLs.

## Build & Run
From the repository root:

```bash
cd relay
cargo build --release
```

Run the binary:

```bash
./target/release/aeri-relay --bind 0.0.0.0:8787
```

- Default bind address is `127.0.0.1:8787`.
- The `RELAY_BIND` environment variable can be used to override the bind address.

## Production TLS
The relay itself does **not** provide TLS. Deploy it behind a reverse proxy that terminates TLS (e.g., Caddy or Nginx) and expose it as `wss://`.

Alternatively, you can deploy the companion server in `../server/` to Cloudflare Workers (free tier) with:

```bash
npx wrangler deploy
```

The Workers implementation offers the same `/connect/{desktop_id}` endpoint, uses SQLite‑backed Durable Objects for state, and supports WebSocket hibernation alongside Jam.

## Protocol

### Endpoint
```
/connect/{desktop_id}?role=desktop|phone&v=1
```

- `desktop_id`: 16‑character lowercase hexadecimal string.
- `role=desktop` requires an additional query parameter `claim=<hex>` where the claim token is 16–128 hex characters (the desktop’s persistent SHA‑256 claim). This prevents others from claiming the same ID.
- `role=phone` attaches to an online desktop.

### Desktop → Phone Attachment
- If the desktop is offline, the relay replies with `{"t":"offline"}` and closes the connection with code **4004**.
- If the desktop already has 8 phones attached, the relay replies with `{"t":"busy"}` and closes with code **4029**.

### Multiplexing
- Each phone receives a unique 32‑bit stream identifier (`sid`).
- Desktop receives a JSON message: `{"t":"open","sid":N}`.
- Phone receives a JSON message: `{"t":"ready","sid":N}`.
- Binary frames from the desktop to the relay are prefixed with a 4‑byte big‑endian `sid`.
- Binary frames from the phone to the relay contain only the raw payload (maximum 128 KiB per binary frame).

### Ping/Pong
Sending a text frame `"ping"` results in the relay responding with a text frame `"pong"`.

## License
`aeri-relay` is licensed under **GPL‑3.0‑only**.