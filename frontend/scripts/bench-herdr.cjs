// Run with node scripts/bench-herdr.cjs. No daemon, PTY or desktop data.
// Include a structured clone per stream delivery as a proxy for IPC cost.
const { Core, frame } = require(process.argv[2] || '../public/herdr');
const assert = require('node:assert/strict');
for (const [size, count, chunk] of [
  [32, 32768, 65536],
  [65536, 64, 1024],
  [1, 20000, 10],
]) {
  const block = frame(7, 0, Buffer.alloc(size, 97));
  const stream = Buffer.concat(Array(count).fill(block));
  const times = [];
  let calls;
  for (let trial = 0; trial < 9; trial++) {
    let bytes = 0;
    calls = 0;
    const c = new Core((id, kind, data) => {
      bytes += structuredClone(Uint8Array.from(data)).length;
      calls++;
    });
    c.ready = true;
    c.buf = Buffer.alloc(0);
    c.channels.set(7, 'bench');
    const start = performance.now();
    for (let i = 0; i < stream.length; i += chunk)
      c.receive(stream.subarray(i, i + chunk));
    times.push(performance.now() - start);
    assert.equal(bytes, size * count);
  }
  console.log({
    size,
    count,
    chunk,
    calls,
    medianMs: times.sort((a, b) => a - b)[4].toFixed(2),
  });
}
