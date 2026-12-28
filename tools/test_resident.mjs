import assert from 'node:assert/strict';
import test from 'node:test';
import {packBuffers, readback} from './resident/readback.js';

function fixture() {
  const errors = [];
  const queue = readback(size => {
    const bytes = new Uint8Array(size);
    return {
      size, bytes,
      mapAsync() {
        assert(!this.mapping && !this.dead);
        this.mapping = Promise.withResolvers();
        return this.mapping.promise;
      },
      getMappedRange(start, length) {
        assert(!this.dead && this.mapping);
        return bytes.buffer.slice(start, start + length);
      },
      unmap() { this.mapping = null; },
      destroy() { this.dead = true; this.mapping?.reject(Error('destroyed')); },
    };
  }, error => errors.push(error));
  function submit(w, value, surface = false) {
    const size = w * (surface ? 8 : 4);
    const buffer = queue.reserve(size);
    buffer.bytes.fill(value);
    queue.start({w, h: 1, size, pitch: 0}, size, 1);
    return buffer;
  }
  return {queue, submit, errors};
}

test('out-of-order completion cannot publish, resize or overwrite the head', async () => {
  const {queue, submit} = fixture();
  const a = submit(2, 1, true), b = submit(3, 2);
  b.mapping.resolve();
  await Promise.resolve();
  assert.equal(queue.ready(), false);
  const memory = new WebAssembly.Memory({initial: 1});
  assert.throws(() => queue.collect(new Uint8Array(8), new Uint8Array(8)), /Unexpected pose/);
  a.mapping.resolve();
  await queue.wait();
  memory.grow(1);
  const colour = new Uint8Array(memory.buffer, 0, 8), surface = new Uint8Array(memory.buffer, 8, 8);
  assert.throws(() => queue.collect(colour, new Uint8Array()), /Unexpected pose/);
  queue.collect(colour, surface);
  assert.deepEqual([...colour, ...surface], Array(16).fill(1));
  const c = submit(5, 3);
  assert(a.dead && !b.dead);
  const dest = new Uint8Array(12);
  queue.collect(dest, new Uint8Array());
  assert.deepEqual([...dest], Array(12).fill(2));
  assert.equal(submit(1, 4), b);
  assert.equal(queue.stats.peak, 2);
  assert.equal(queue.stats.capacity, 32);
  queue.cancel();
  assert(c.dead && b.dead);
});

test('backpressure, cancellation and late map callbacks are terminal', async () => {
  const {queue, submit, errors} = fixture();
  const buffers = Array.from({length: 18}, () => submit(1, 0));
  assert.throws(() => submit(1, 0), /full/);
  buffers[0].mapping.resolve();
  const wait = queue.wait();
  queue.cancel();
  await wait;
  assert(buffers.every(b => b.dead));
  assert.equal(queue.length, 0);
  assert.throws(() => queue.ready(), /cancelled/);
  assert.throws(() => queue.collect(new Uint8Array(4), new Uint8Array()), /cancelled/);
  assert.throws(() => submit(1, 0), /cancelled/);
  assert.deepEqual(errors, []);
});

test('a rejected later map invalidates the run and releases a waiting head', async () => {
  const {queue, submit, errors} = fixture();
  submit(2, 0);
  const wait = queue.wait();
  const lost = Error('device lost');
  submit(1, 0).mapping.reject(lost);
  await wait;
  assert.deepEqual(errors, [lost]);
  assert.throws(() => queue.ready(), lost);
  assert.equal(queue.length, 0);
});

test('GL packs two planes per fence, polls in order and reuses an idle buffer', () => {
  let value = 0, pairs = 0, allocations = 0;
  const gl = {
    WAIT_FAILED: -1, TIMEOUT_EXPIRED: 0,
    createBuffer() { allocations++; return {}; },
    bindBuffer(_, slot) { this.bound = slot; },
    bufferData(_, n) { this.bound.bytes = new Uint8Array(n); },
    readPixels(x, y, w, h, format, type, offset) { this.bound.bytes.fill(++value, offset); },
    getBufferSubData(_, offset, dest) { dest.set(this.bound.bytes.subarray(offset, offset+dest.length)); },
    fenceSync() { return {status: 0}; },
    clientWaitSync(fence) { return fence.status++; },
    deleteSync() {}, deleteBuffer() { allocations--; },
  };
  const original = gl.readPixels;
  const raw = () => gl.readPixels(0, 0, 1, 1, 0, 0, new Uint8Array(4));
  const pbo = packBuffers(gl, raw, () => pairs++);
  for (let i = 0; i < 4; i++) pbo.read();
  assert.equal(gl.readPixels, original);
  assert.equal(gl.bound, null);
  assert.equal(pairs, 2);
  const a = new Uint8Array(4), b = new Uint8Array(4);
  for (let i = 0; i < 2; i++) {
    assert(!pbo.ready());
    assert(pbo.ready());
    pbo.collect(a, b);
    assert.deepEqual([...a], Array(4).fill(2*i+1));
    assert.deepEqual([...b], Array(4).fill(2*i+2));
  }
  assert.equal(pbo.length, 0);
  pbo.read();
  assert.equal(allocations, 2);
  pbo.cancel();
  assert.equal(allocations, 0);
});
