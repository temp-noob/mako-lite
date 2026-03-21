# Mako-Lite: Roadmap to Production-Ready Speculative Commit

This document outlines the work required to transform this proof-of-concept into a usable database component.

---

## Phase 1: Core Safety Mechanisms (Critical)

### 1.1 Implement Rollback/Abort Mechanism
- [ ] Create undo log structure to track pre-modification state
- [ ] Implement `rollback_transaction()` function that reverts state changes
- [ ] Add compensation logic for failed speculative transactions
- [ ] Transition transactions to `Aborted` status (currently defined but unused)
- [ ] Handle cascading rollbacks when dependent transactions must abort

### 1.2 Conflict Detection & Validation
- [ ] Track read-set and write-set for each transaction
- [ ] Implement dependency graph between concurrent speculative transactions
- [ ] Add serializability validation before finalizing commits
- [ ] Detect write-write conflicts between speculative transactions
- [ ] Detect read-write conflicts (transaction read stale data)
- [ ] Implement abort triggers when conflicts are detected

### 1.3 Transaction Ordering & Dependencies
- [ ] Assign monotonic sequence numbers to transactions
- [ ] Track which speculative transactions depend on others
- [ ] Ensure commit order respects dependencies
- [ ] Block reads of uncommitted speculative writes from other transactions

---

## Phase 2: Durability & Persistence

### 2.1 Write-Ahead Log (WAL)
- [ ] Design WAL format (log sequence number, transaction data, checksum)
- [ ] Implement WAL writer with fsync guarantees
- [ ] Log transactions BEFORE speculative execution
- [ ] Implement log truncation after confirmed commits

### 2.2 Crash Recovery
- [ ] Implement recovery procedure on startup
- [ ] Replay committed transactions from WAL
- [ ] Rollback incomplete speculative transactions
- [ ] Reconstruct in-memory state from persistent log

### 2.3 Checkpointing
- [ ] Periodic state snapshots to reduce recovery time
- [ ] Coordinate checkpoints with WAL truncation
- [ ] Handle checkpoint during active speculation

---

## Phase 3: Real Replication

### 3.1 Multi-Node Architecture
- [ ] Replace simulated `replicate_with_delay()` with actual network calls
- [ ] Implement follower nodes that receive replication messages
- [ ] Add acknowledgment messages from followers
- [ ] Implement quorum-based commit decisions

### 3.2 Consensus Protocol
- [ ] Implement Raft or simplified consensus for leader election
- [ ] Handle leader failures and failover
- [ ] Ensure log consistency across nodes
- [ ] Implement view change protocol

### 3.3 Network Failure Handling
- [ ] Add timeouts for replication acknowledgments
- [ ] Handle partial replication failures
- [ ] Implement retry logic with exponential backoff
- [ ] Detect and handle network partitions

---

## Phase 4: Concurrency & Performance

### 4.1 Fine-Grained Locking
- [ ] Replace single global `Mutex<HashMap>` with per-key locks
- [ ] Implement lock-free data structures where possible
- [ ] Add lock timeout and deadlock detection
- [ ] Support lock escalation for multi-key transactions

### 4.2 Multi-Version Concurrency Control (MVCC)
- [ ] Store multiple versions of each key with timestamps
- [ ] Implement snapshot isolation for read transactions
- [ ] Add garbage collection for old versions
- [ ] Support read-only transactions without locking

### 4.3 Batch Processing
- [ ] Group multiple transactions for batch replication
- [ ] Amortize replication latency across transaction groups
- [ ] Implement group commit optimization

---

## Phase 5: Extended Functionality

### 5.1 Multi-Key Transactions
- [ ] Support transactions touching multiple keys
- [ ] Implement distributed locking across keys
- [ ] Handle partial failures in multi-key operations
- [ ] Atomic commit for multi-key transactions

### 5.2 Read Operations
- [ ] Implement speculative reads with proper isolation
- [ ] Support different isolation levels (read committed, snapshot, serializable)
- [ ] Optimize read-only transaction paths
- [ ] Handle reads of speculatively written data

### 5.3 Query Interface
- [ ] Add basic query API beyond simple key-value operations
- [ ] Support range queries
- [ ] Implement secondary indexes (optional)

---

## Phase 6: Adaptive Behavior

### 6.1 Conflict Rate Monitoring
- [ ] Track speculation success/failure rates
- [ ] Monitor abort frequency per transaction type
- [ ] Collect latency statistics

### 6.2 Adaptive Mode Selection
- [ ] Automatically fall back to 2PC when conflict rate is high
- [ ] Tune speculation window based on observed patterns
- [ ] Per-key or per-workload speculation policies

### 6.3 Backpressure Handling
- [ ] Limit concurrent speculative transactions
- [ ] Queue transactions when speculation buffer is full
- [ ] Graceful degradation under load

---

## Phase 7: Observability & Operations

### 7.1 Logging & Metrics
- [ ] Add structured logging (tracing crate)
- [ ] Export metrics (speculation rate, abort rate, latency percentiles)
- [ ] Add transaction tracing for debugging

### 7.2 Testing Infrastructure
- [ ] Unit tests for rollback logic
- [ ] Integration tests for multi-node scenarios
- [ ] Property-based testing for consistency invariants
- [ ] Chaos testing (network failures, node crashes)
- [ ] Jepsen-style consistency testing

### 7.3 Configuration
- [ ] Make network latency configurable
- [ ] Configurable speculation limits
- [ ] Tunable replication quorum size

---

## Priority Order

For a minimal viable implementation, focus on these in order:

1. **Rollback mechanism** (Phase 1.1) - Without this, speculative execution is unsafe
2. **Conflict detection** (Phase 1.2) - Required to know when to rollback
3. **WAL** (Phase 2.1) - Required for durability
4. **Real replication** (Phase 3.1) - Replace simulation with actual distributed system
5. **Fine-grained locking** (Phase 4.1) - Required for practical concurrency

---

## Current State Summary

| Component | Status | Notes |
|-----------|--------|-------|
| Basic speculation | ✅ Done | Works for single-key, no-conflict scenario |
| Replication | ⚠️ Simulated | 100ms sleep, no actual network |
| Rollback | ❌ Missing | `Aborted` status unused |
| Conflict detection | ❌ Missing | No read/write set tracking |
| Durability | ❌ Missing | In-memory only |
| Multi-node | ❌ Missing | Single node simulation |
| ACID guarantees | ❌ Incomplete | Only mutex-based isolation |

---

## References

- Original Mako paper: "Mako: Speeding up Transaction Commits" (SIGMOD)
- Related: "Decoupling lock managers from relational query engines"
- Raft consensus: https://raft.github.io/
- MVCC design: PostgreSQL internals documentation
