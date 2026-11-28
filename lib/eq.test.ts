import test from 'node:test';
import assert from 'node:assert/strict';
import { applyEqPreset, clampBandGain, computePreampDb, DEFAULT_EQ_STATE, EQ_FREQUENCIES } from './eq';

test('EQ has 10 standard ytm-rs frequency bands', () => {
  assert.equal(EQ_FREQUENCIES.length, 10);
  assert.deepEqual([...EQ_FREQUENCIES], [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]);
});

test('computePreampDb attenuates by max positive boost when preventClipping is enabled', () => {
  const bands = [6, 4, 2, 0, -2, 0, 1, 3, 2, 1];
  assert.equal(computePreampDb(bands, true), -6);
  assert.equal(computePreampDb(bands, false), 0);
  assert.equal(computePreampDb([-3, -2, -1], true), 0);
});

test('applyEqPreset switches bands cleanly and clampBandGain clamps out-of-range dB', () => {
  const rock = applyEqPreset(DEFAULT_EQ_STATE, 'Rock');
  assert.equal(rock.preset, 'Rock');
  assert.equal(rock.bands.length, 10);
  assert.equal(rock.bands[0], 4);
  assert.equal(clampBandGain(25), 12);
  assert.equal(clampBandGain(-30), -12);
});
