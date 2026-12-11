// Clock-level 8088 BIU/EU simulator for fitting against SingleStepTests/8088 V2 traces.
// Time unit: the trace's cycle index (queue status as reported, one clock after the read).
//
// EU program steps:
//   {q:1, first, after}   read the next instruction byte; `after` internal clocks follow
//   {q:1, suspend}        ... and suspend prefetch at once (the last byte of a jump)
//   {fl:n}                flush the queue n clocks after the request (or the bus going idle)
//   {d:n}                 n internal clocks
//   {b:'MEMR'|'MEMW'|'IOR'|'IOW', w}  bus transfer (w: word = two byte cycles back to back)
//   {q:1, first:true, end:true}  first byte of the next instruction: the trace ends here
const P = {
  availLag: 3, // byte latched in T3 at clock c is readable (reported) at c+availLag
  fullDelay: 2, // code fetch T1 no earlier than this after a reported read from a full queue
  idleReq: 2, // EU request at r while the bus is idle: T1 at r+idleReq
  lateReq: 3, // EU request at T4 of a cycle: T1 at r+lateReq
  resumeRead: 2, // EU continues at last read cycle's T3 + resumeRead
  resumeWrite: 1, // EU continues at last write cycle's T3 + resumeWrite
  chainBy: +(process.env.CHAINBY || 2),
  fullReq: +(process.env.FULLREQ || 3),
  flushBus: +(process.env.FLUSHBUS || 4),
  flushBusEu: +(process.env.FLUSHBUSEU || 1), // ... after an EU (not code) cycle // queue flush no earlier than this after the bus goes idle
  suspendedFetchHold: +(process.env.SFH ?? 5), // EU T1 no earlier than this after a code fetch that ended while suspended
  flushRestart: 2, // code fetch T1 this long after a queue flush
  // fullReq: EU request while idle with a full queue: T1 at r+fullReq // a request made at least this many clocks before T4 runs right after it
};

function simulate(prog, warmQueue, params = P, maxT = 4000) {
  const q = []; // reported-availability times of queued bytes
  let bus = null; // {kind, state, eu, left}
  let lastFullRead = -100;
  if (warmQueue > 0) for (let i = 0; i < warmQueue; i++) q.push(-100);
  else {
    q.push(-100);
    bus = { kind: 'CODE', state: 2 };
  }
  const occupancy = () => q.length + (bus && bus.kind === 'CODE' && bus.state <= 3 ? 1 : 0);
  let suspendHold = false, euNotBefore = -100, lastBusEu = false, suspendAt = Infinity, pc = 0, euReady = 0, req = null, waitBus = false, ended = -1, busFreeAt = 0, fetchNotBefore = -100;
  const trace = [];
  for (let t = 0; t < maxT; t++) {
    let qop = '-', readNow = false;
    // ---- EU ----
    while (!waitBus && pc < prog.length && t >= euReady) {
      const s = prog[pc];
      if (s.q) {
        if (readNow || !(q.length && q[0] <= t)) break;
        const wasFull = occupancy() >= 4;
        q.shift();
        qop = s.first ? 'F' : 'S';
        if (wasFull) lastFullRead = t;
        if (s.end) { ended = t; break; }
        if (s.suspend) suspendAt = t + 1; // the EU stops prefetch at once (a jump is coming)
        pc++; euReady = t + (s.after || 0); readNow = true; // one queue read per clock; other EU work may follow in the same clock
        if (euReady > t) break;
      } else if (s.d !== undefined) {
        pc++; euReady = t + s.d;
        if (s.d > 0) break;
      } else if (s.sus) {
        suspendAt = Math.min(suspendAt, t + 1); suspendHold = !!s.hold; pc++;
      } else if (s.fl !== undefined) {
        req = { kind: 'FLUSH', r: t, n: s.fl }; suspendAt = Math.min(suspendAt, t + 1);
        waitBus = true; pc++;
        break;
      } else if (s.b) {
        req = { kind: s.b, left: s.w ? 2 : 1, r: t, late: false, full: !bus && occupancy() >= 4 && t < suspendAt };
        waitBus = true; pc++;
        break;
      }
    }
    if (ended >= 0) { trace.push(['Ti', 'PASV', qop]); break; }
    // ---- BIU: start a cycle from idle ----
    if (!bus && req && req.kind === 'FLUSH') {
      if (t >= Math.max(req.r, busFreeAt) + req.n) {
        q.length = 0; qop = 'E'; suspendAt = Infinity; suspendHold = false; req = null; waitBus = false; euReady = t + 1;
        fetchNotBefore = t + params.flushRestart; lastFullRead = -100;
      }
    } else if (!bus) {
      if (req && t >= euNotBefore && t >= req.r + (req.late ? params.lateReq : req.full ? (params.fullReq ?? params.idleReq) : params.idleReq)) {
        bus = { kind: req.kind, state: 1, eu: true, left: req.left }; req = null;
      } else if ((!req || (req.r === t && (req.kind === 'MEMW' || req.kind === 'IOW'))) && t < suspendAt && occupancy() < 4 && t >= lastFullRead + params.fullDelay && t >= fetchNotBefore) {
        bus = { kind: 'CODE', state: 1 };
      }
    }
    const tstate = bus ? 'T' + bus.state : 'Ti';
    const status = bus && bus.state <= 2 ? bus.kind : 'PASV';
    trace.push([tstate, status, qop]);
    // ---- advance to the next clock ----
    if (bus) {
      if (bus.state === 3 && bus.kind === 'CODE') q.push(t + params.availLag);
      if (bus.state === 3 && bus.eu && bus.left === 1) {
        waitBus = false;
        euReady = t + (bus.kind === 'MEMW' || bus.kind === 'IOW' ? params.resumeWrite : params.resumeRead);
      }
      if (bus.state === 4) {
        busFreeAt = t + 1; lastBusEu = !!bus.eu;
        // a code fetch that ends while prefetch is suspended holds off the next EU cycle
        if (!bus.eu && suspendHold && t + 1 >= suspendAt) euNotBefore = t + 1 + params.suspendedFetchHold;
        const done = bus;
        bus = null;
        if (done.eu && done.left > 1) {
          bus = { kind: done.kind, state: 0, eu: true, left: done.left - 1 };
        } else {
          if (req && req.kind !== 'FLUSH' && req.r <= t - (params.chainBy || 1)) {
            bus = { kind: req.kind, state: 0, eu: true, left: req.left }; req = null;
          } else if (req && req.kind !== 'FLUSH') {
            req.late = true; req.r = t;
          } else if (!req && t + 1 < suspendAt && occupancy() < 4 && t + 1 >= lastFullRead + params.fullDelay && t + 1 >= fetchNotBefore) {
            bus = { kind: 'CODE', state: 0 };
          }
        }
      }
      if (bus) bus.state++;
    }
  }
  return { trace, n: ended };
}

module.exports = { simulate, P };
