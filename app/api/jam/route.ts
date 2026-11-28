import { NextRequest, NextResponse } from 'next/server';
import fs from 'node:fs';
import type { JamRoom, Track } from '@/lib/types';

const STORE_PATH = '/tmp/ytm_rs_jams.json';

function readRooms(): Record<string, JamRoom> {
  try {
    if (fs.existsSync(STORE_PATH)) {
      return JSON.parse(fs.readFileSync(STORE_PATH, 'utf8'));
    }
  } catch {
    // ignore
  }
  return {};
}

function writeRooms(rooms: Record<string, JamRoom>) {
  try {
    // Prune rooms older than 12 hours
    const cutoff = Date.now() - 12 * 3600 * 1000;
    for (const code of Object.keys(rooms)) {
      if (rooms[code].updatedAt < cutoff) delete rooms[code];
    }
    fs.writeFileSync(STORE_PATH, JSON.stringify(rooms));
  } catch {
    // ignore
  }
}

function makeCode(): string {
  const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
  let out = '';
  for (let i = 0; i < 6; i++) {
    out += chars[Math.floor(Math.random() * chars.length)];
  }
  return out;
}

export async function GET(req: NextRequest) {
  const code = (req.nextUrl.searchParams.get('code') || '').trim().toUpperCase();
  if (!code) {
    return NextResponse.json({ error: 'Missing jam code' }, { status: 400 });
  }
  const rooms = readRooms();
  const room = rooms[code];
  if (!room) {
    return NextResponse.json({ error: 'Jam room not found' }, { status: 404 });
  }
  return NextResponse.json({ room });
}

export async function POST(req: NextRequest) {
  const body = await req.json().catch(() => ({}));
  const action: string = body.action || '';
  const rooms = readRooms();

  if (action === 'create') {
    const hostId = String(body.participantId || 'host-' + Date.now());
    const hostName = String(body.name || 'Guest').trim() || 'Guest';
    let code = makeCode();
    while (rooms[code]) code = makeCode();

    const room: JamRoom = {
      code,
      hostId,
      hostName,
      allowGuestControl: Boolean(body.allowGuestControl),
      allowGuestQueue: body.allowGuestQueue !== false,
      currentTrack: (body.currentTrack as Track | null) || null,
      isPlaying: Boolean(body.isPlaying),
      positionSec: Number(body.positionSec) || 0,
      updatedAt: Date.now(),
      queue: Array.isArray(body.queue) ? body.queue.slice(0, 50) : [],
      participants: [{ id: hostId, name: hostName, isHost: true, joinedAt: Date.now() }],
    };
    rooms[code] = room;
    writeRooms(rooms);
    return NextResponse.json({ room });
  }

  const code = String(body.code || '').trim().toUpperCase();
  const room = rooms[code];
  if (!room) {
    return NextResponse.json({ error: 'Jam room not found' }, { status: 404 });
  }

  const participantId = String(body.participantId || '');

  if (action === 'join') {
    const name = String(body.name || 'Guest').trim() || 'Guest';
    const existing = room.participants.find((p) => p.id === participantId);
    if (!existing) {
      if (room.participants.length >= 16) {
        return NextResponse.json({ error: 'Jam room is full (max 16 listeners)' }, { status: 400 });
      }
      room.participants.push({ id: participantId, name, isHost: false, joinedAt: Date.now() });
    } else {
      existing.name = name;
    }
    room.updatedAt = Date.now();
    writeRooms(rooms);
    return NextResponse.json({ room });
  }

  if (action === 'leave') {
    room.participants = room.participants.filter((p) => p.id !== participantId);
    if (room.participants.length === 0 || participantId === room.hostId) {
      delete rooms[code];
      writeRooms(rooms);
      return NextResponse.json({ closed: true });
    }
    room.updatedAt = Date.now();
    writeRooms(rooms);
    return NextResponse.json({ room });
  }

  if (action === 'sync') {
    const isHost = participantId === room.hostId;
    if (isHost || room.allowGuestControl) {
      if (body.currentTrack !== undefined) room.currentTrack = body.currentTrack;
      if (typeof body.isPlaying === 'boolean') room.isPlaying = body.isPlaying;
      if (typeof body.positionSec === 'number') room.positionSec = body.positionSec;
    }
    if ((isHost || room.allowGuestQueue) && Array.isArray(body.queue)) {
      room.queue = body.queue.slice(0, 50);
    }
    if (isHost) {
      if (typeof body.allowGuestControl === 'boolean') room.allowGuestControl = body.allowGuestControl;
      if (typeof body.allowGuestQueue === 'boolean') room.allowGuestQueue = body.allowGuestQueue;
    }
    room.updatedAt = Date.now();
    writeRooms(rooms);
    return NextResponse.json({ room });
  }

  return NextResponse.json({ error: 'Unknown action' }, { status: 400 });
}
