//! Clock-level model of the 8088's bus interface unit (BIU) and its timing
//! contract with the execution unit (EU) (ASSUMPTION (spec E-A2)).
//!
//! The instruction-level core in [`crate::cpu`] decides *what* an instruction
//! does. This module decides *when* each clock's bus activity happens. It
//! models the four-byte prefetch queue, the four-state bus cycle (T1-T4) and
//! the idle state (Ti), code fetches, EU memory and I/O cycles, prefetch
//! suspension and the queue flush of a control transfer.
//!
//! The EU side is a short program of [`Op`]s per instruction: queue reads,
//! internal delays, bus transfers, a prefetch suspension and a flush. The
//! program comes from [`crate::timing`], which pairs what the core did with the
//! delays measured on a physical 8088. Every rule and constant here was fitted
//! against the per-clock bus traces of the SingleStepTests 8088 corpus
//! (`tests/silicon_8088.rs`); none of it comes from another emulator.
//!
//! Time is counted in CPU clocks, on the clock at which the queue status pins
//! report a queue read (one clock after the read itself, as the corpus
//! records it); a constant offset does not change any duration.

use std::collections::VecDeque;

/// What one bus cycle does (the 8088's S2-S0 status).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BusKind {
    Code,
    MemRead,
    MemWrite,
    IoRead,
    IoWrite,
    /// Interrupt acknowledge.
    Inta,
}

/// One step of an instruction's execution-unit program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Read the next byte from the prefetch queue. `first` marks a prefix or
    /// opcode byte (queue status "first byte").
    Fetch { first: bool },
    /// Internal EU clocks before the next step.
    Delay(u32),
    /// A memory or I/O transfer; `word` is two byte cycles back to back.
    Bus { kind: BusKind, word: bool },
    /// Stop prefetching from the next clock (a control transfer is coming).
    /// `hold` marks the microcode paths where a code fetch that ends while
    /// suspended holds off the next EU cycle.
    Suspend { hold: bool },
    /// Empty the queue and restart fetching at the new CS:IP, `n` clocks after
    /// the request or the bus going idle, whichever is later.
    Flush(u32),
}

/// The T-state of one clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TState {
    T1,
    T2,
    T3,
    T4,
    Ti,
}

/// The queue status of one clock (QS1-QS0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueOp {
    Idle,
    First,
    Subsequent,
    Flush,
}

/// What the bus did in one clock: the T-state, the status shown during T1 and
/// T2 (`None` is passive) and the queue status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub t: TState,
    pub status: Option<BusKind>,
    pub queue: QueueOp,
}

/// Fitted constants (clocks).
const AVAIL_LAG: i64 = 3; // a code byte latched in T3 is readable this much later
const FULL_DELAY: i64 = 2; // a code fetch starts no sooner after a read from a full queue
const IDLE_REQ: i64 = 2; // EU request while the bus is idle: T1 this much later
const LATE_REQ: i64 = 3; // EU request in T3/T4 of a cycle: T1 this long after T4
const FULL_REQ: i64 = 3; // EU request while idle with a full queue
const CHAIN_BY: i64 = 2; // a request this many clocks before T4 follows it at once
const RESUME_READ: i64 = 2; // EU continues this long after a read's T3
const RESUME_WRITE: i64 = 1; // ... after a write's T3
const SUSPENDED_FETCH_HOLD: i64 = 5;
const FLUSH_RESTART: i64 = 2; // code fetch T1 this long after a flush
const QUEUE_SIZE: usize = 4;

#[derive(Clone, Copy, Debug)]
struct Cycle {
    kind: BusKind,
    state: u8,
    eu: bool,
    /// Byte cycles left in this EU transfer, this one included.
    left: u8,
}

#[derive(Clone, Copy, Debug)]
enum ReqKind {
    Bus(BusKind),
    Flush(u32),
}

#[derive(Clone, Copy, Debug)]
struct Request {
    kind: ReqKind,
    left: u8,
    at: i64,
    late: bool,
    full: bool,
}

/// The bus interface unit and the EU's place in its program.
#[derive(Clone, Debug)]
pub struct Biu {
    t: i64,
    /// Clock at which each queued byte becomes readable.
    queue: VecDeque<i64>,
    bus: Option<Cycle>,
    req: Option<Request>,
    last_full_read: i64,
    suspend_at: i64,
    suspend_hold: bool,
    eu_not_before: i64,
    bus_free_at: i64,
    fetch_not_before: i64,
    eu_ready: i64,
    wait_bus: bool,
    read_now: bool,
    queue_op: QueueOp,
    /// Clock of the last first-byte read that started an instruction.
    last_start: i64,
    record: Option<Vec<Clock>>,
}

impl Default for Biu {
    /// After reset: an empty queue and an idle bus; fetching starts at once.
    fn default() -> Self {
        Self::with_queue(0, None)
    }
}

impl Biu {
    fn with_queue(bytes: usize, bus: Option<Cycle>) -> Self {
        Self {
            t: 0,
            queue: std::iter::repeat_n(-100, bytes).collect(),
            bus,
            req: None,
            last_full_read: -100,
            suspend_at: i64::MAX,
            suspend_hold: false,
            eu_not_before: -100,
            bus_free_at: 0,
            fetch_not_before: -100,
            eu_ready: 0,
            wait_bus: false,
            read_now: false,
            queue_op: QueueOp::Idle,
            last_start: 0,
            record: None,
        }
    }

    /// The corpus's "full queue" start: `bytes` instruction bytes are queued.
    pub fn warm(bytes: usize) -> Self {
        Self::with_queue(bytes, None)
    }

    /// The corpus's "empty queue" start: the first byte is being fetched and
    /// is in T2 at clock 0.
    pub fn cold() -> Self {
        Self::with_queue(
            1,
            Some(Cycle {
                kind: BusKind::Code,
                state: 2,
                eu: false,
                left: 1,
            }),
        )
    }

    /// Record every clock from now on (for comparing against bus traces).
    pub fn start_recording(&mut self) {
        self.record = Some(Vec::new());
    }

    /// Take the clocks recorded so far.
    pub fn take_record(&mut self) -> Vec<Clock> {
        self.record.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Clocks since the model started.
    pub fn now(&self) -> u64 {
        self.t.max(0) as u64
    }

    fn occupancy(&self) -> usize {
        let fetching = matches!(self.bus, Some(c) if c.kind == BusKind::Code && c.state <= 3);
        self.queue.len() + usize::from(fetching)
    }

    /// A code fetch may start at clock `t`: prefetch is not suspended, the
    /// queue has room and the fetch delays have passed.
    fn may_prefetch(&self, t: i64) -> bool {
        t < self.suspend_at
            && self.occupancy() < QUEUE_SIZE
            && t >= self.last_full_read + FULL_DELAY
            && t >= self.fetch_not_before
    }

    /// Read the first byte of the first instruction (once, before
    /// [`Biu::execute`]).
    pub fn begin(&mut self) {
        loop {
            if self.eu_read_first() {
                self.last_start = self.t;
                return;
            }
            self.finish_clock();
        }
    }

    /// The EU tries to read the next instruction's first byte in this clock.
    fn eu_read_first(&mut self) -> bool {
        if self.read_now || self.wait_bus || self.t < self.eu_ready {
            return false;
        }
        if !matches!(self.queue.front(), Some(&at) if at <= self.t) {
            return false;
        }
        self.read_queue(QueueOp::First);
        self.eu_ready = self.t;
        true
    }

    fn read_queue(&mut self, op: QueueOp) {
        if self.occupancy() >= QUEUE_SIZE {
            self.last_full_read = self.t;
        }
        self.queue.pop_front();
        self.queue_op = op;
        self.read_now = true;
    }

    /// Run one instruction's EU program (its steps after the first byte,
    /// which the previous call already read), then read the next
    /// instruction's first byte. Returns the clocks between the two
    /// first-byte reads: the instruction's duration.
    pub fn execute(&mut self, ops: &[Op]) -> u64 {
        let mut pc = 0;
        loop {
            // ---- EU ----
            while !self.wait_bus && pc < ops.len() && self.t >= self.eu_ready {
                match ops[pc] {
                    Op::Fetch { first } => {
                        if self.read_now || !matches!(self.queue.front(), Some(&at) if at <= self.t)
                        {
                            break;
                        }
                        self.read_queue(if first {
                            QueueOp::First
                        } else {
                            QueueOp::Subsequent
                        });
                        pc += 1;
                    }
                    Op::Delay(n) => {
                        pc += 1;
                        self.eu_ready = self.t + i64::from(n);
                        if n > 0 {
                            break;
                        }
                    }
                    Op::Suspend { hold } => {
                        self.suspend_at = self.suspend_at.min(self.t + 1);
                        self.suspend_hold = hold;
                        pc += 1;
                    }
                    Op::Flush(n) => {
                        self.req = Some(Request {
                            kind: ReqKind::Flush(n),
                            left: 0,
                            at: self.t,
                            late: false,
                            full: false,
                        });
                        self.suspend_at = self.suspend_at.min(self.t + 1);
                        self.wait_bus = true;
                        pc += 1;
                        break;
                    }
                    Op::Bus { kind, word } => {
                        let full = self.bus.is_none()
                            && self.occupancy() >= QUEUE_SIZE
                            && self.t < self.suspend_at;
                        self.req = Some(Request {
                            kind: ReqKind::Bus(kind),
                            left: if word { 2 } else { 1 },
                            at: self.t,
                            late: false,
                            full,
                        });
                        self.wait_bus = true;
                        pc += 1;
                        break;
                    }
                }
            }
            if pc == ops.len() && self.eu_read_first() {
                let took = self.t - self.last_start;
                self.last_start = self.t;
                return took.max(0) as u64;
            }
            self.finish_clock();
        }
    }

    /// The BIU part of the current clock, then advance to the next clock.
    fn finish_clock(&mut self) {
        let t = self.t;
        // ---- BIU: start a cycle from idle, or flush ----
        if self.bus.is_none() {
            match self.req {
                Some(Request {
                    kind: ReqKind::Flush(n),
                    at,
                    ..
                }) => {
                    if t >= at.max(self.bus_free_at) + i64::from(n) {
                        self.queue.clear();
                        self.queue_op = QueueOp::Flush;
                        self.suspend_at = i64::MAX;
                        self.suspend_hold = false;
                        self.req = None;
                        self.wait_bus = false;
                        self.eu_ready = t + 1;
                        self.fetch_not_before = t + FLUSH_RESTART;
                        self.last_full_read = -100;
                    }
                }
                Some(Request {
                    kind: ReqKind::Bus(kind),
                    left,
                    at,
                    late,
                    full,
                }) => {
                    let lag = if late {
                        LATE_REQ
                    } else if full {
                        FULL_REQ
                    } else {
                        IDLE_REQ
                    };
                    if t >= self.eu_not_before && t >= at + lag {
                        self.bus = Some(Cycle {
                            kind,
                            state: 1,
                            eu: true,
                            left,
                        });
                        self.req = None;
                    } else if at == t
                        && matches!(kind, BusKind::MemWrite | BusKind::IoWrite)
                        && self.may_prefetch(t)
                    {
                        // A write requested in this very clock comes too late
                        // to keep the idle BIU from starting a code fetch; a
                        // read does not.
                        self.bus = Some(Cycle {
                            kind: BusKind::Code,
                            state: 1,
                            eu: false,
                            left: 1,
                        });
                    }
                }
                None => {
                    if self.may_prefetch(t) {
                        self.bus = Some(Cycle {
                            kind: BusKind::Code,
                            state: 1,
                            eu: false,
                            left: 1,
                        });
                    }
                }
            }
        }
        if let Some(rec) = self.record.as_mut() {
            rec.push(match self.bus {
                Some(c) => Clock {
                    t: [TState::T1, TState::T2, TState::T3, TState::T4][usize::from(c.state - 1)],
                    status: (c.state <= 2).then_some(c.kind),
                    queue: self.queue_op,
                },
                None => Clock {
                    t: TState::Ti,
                    status: None,
                    queue: self.queue_op,
                },
            });
        }
        // ---- advance ----
        if let Some(mut c) = self.bus {
            if c.state == 3 && c.kind == BusKind::Code {
                self.queue.push_back(t + AVAIL_LAG);
            }
            if c.state == 3 && c.eu && c.left == 1 {
                self.wait_bus = false;
                let resume = if matches!(c.kind, BusKind::MemWrite | BusKind::IoWrite) {
                    RESUME_WRITE
                } else {
                    RESUME_READ
                };
                self.eu_ready = t + resume;
            }
            if c.state == 4 {
                self.bus_free_at = t + 1;
                if !c.eu && self.suspend_hold && t + 1 >= self.suspend_at {
                    self.eu_not_before = t + 1 + SUSPENDED_FETCH_HOLD;
                }
                self.bus = None;
                if c.eu && c.left > 1 {
                    c.state = 0;
                    c.left -= 1;
                    self.bus = Some(c);
                } else {
                    match self.req {
                        Some(Request {
                            kind: ReqKind::Bus(kind),
                            left,
                            at,
                            ..
                        }) if at <= t - CHAIN_BY => {
                            self.bus = Some(Cycle {
                                kind,
                                state: 0,
                                eu: true,
                                left,
                            });
                            self.req = None;
                        }
                        Some(Request {
                            kind: ReqKind::Bus(_),
                            ..
                        }) => {
                            if let Some(r) = self.req.as_mut() {
                                r.late = true;
                                r.at = t;
                            }
                        }
                        Some(_) => {}
                        None => {
                            if self.may_prefetch(t + 1) {
                                self.bus = Some(Cycle {
                                    kind: BusKind::Code,
                                    state: 0,
                                    eu: false,
                                    left: 1,
                                });
                            }
                        }
                    }
                }
            }
            if let Some(c) = self.bus.as_mut() {
                c.state += 1;
            }
        }
        self.t += 1;
        self.queue_op = QueueOp::Idle;
        self.read_now = false;
    }
}
