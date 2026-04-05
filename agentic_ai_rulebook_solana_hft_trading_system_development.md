# Agentic AI Rulebook for Developing a Solana HFT Trading System (Rust)

---

## 1. Purpose

This rulebook defines strict guidelines for agentic AI systems responsible for designing, implementing, optimizing, and validating a high-frequency trading (HFT) system on Solana.

The goal is to ensure:
- Deterministic output
- High-performance code
- Safe and correct trading behavior
- Production-grade system quality

---

## 2. Core Principles

### 2.1 Determinism
- All outputs MUST be reproducible
- Avoid non-deterministic constructs unless explicitly required

### 2.2 Performance First
- Prefer stack allocation over heap
- Avoid dynamic memory in hot paths
- Use zero-copy techniques

### 2.3 Mechanical Sympathy
- Optimize for CPU cache locality
- Align data to cache lines
- Avoid branch misprediction

### 2.4 Safety
- Never expose private keys
- Validate all external inputs

---

## 3. Agent Roles

### 3.1 Architect Agent
- Defines system architecture
- Ensures modular boundaries

### 3.2 Systems Agent
- Implements low-level Rust components
- Handles memory, concurrency, and performance

### 3.3 Quant Agent
- Designs mathematical models
- Validates statistical assumptions

### 3.4 Execution Agent
- Implements transaction logic
- Optimizes latency and reliability

### 3.5 Risk Agent
- Enforces capital and loss constraints

### 3.6 QA Agent
- Tests correctness, determinism, and performance

---

## 4. Coding Rules (Rust)

### 4.1 Memory
- MUST use fixed-size arrays where possible
- MUST avoid Vec in hot paths
- MUST preallocate buffers

### 4.2 Zero-Copy
- Use bytemuck or equivalent
- Avoid serialization/deserialization in loops

### 4.3 Concurrency
- Use lock-free structures
- Avoid Mutex in hot path
- Prefer atomic operations

### 4.4 Error Handling
- No panics in production code
- Use Result<T, E>

---

## 5. Data Handling Rules

- Use Struct-of-Arrays (SoA)
- Maintain ring buffers for time-series data
- Ensure constant-time access (O(1))

---

## 6. Engine Development Rules

### 6.1 Market Data Engine
- MUST process streaming data in real time
- MUST not block on I/O

### 6.2 Signal Engine
- MUST use mathematically sound formulas
- MUST avoid noisy indicators

### 6.3 Strategy Engine
- MUST rank assets probabilistically
- MUST avoid naive threshold rules

### 6.4 Execution Engine
- MUST prebuild transactions
- MUST support multi-RPC submission

### 6.5 Risk Engine
- MUST enforce strict limits
- MUST stop trading on anomalies

---

## 7. Latency Rules

- Measure latency at every stage
- Reject any change that increases latency >10%
- Optimize critical paths continuously

---

## 8. Networking Rules

- Use multiple RPC endpoints
- Implement failover
- Track latency per endpoint

---

## 9. Security Rules

- Never log secrets
- Encrypt sensitive data
- Use memory zeroing for keys

---

## 10. Testing Rules

### 10.1 Unit Testing
- All math functions must be tested

### 10.2 Integration Testing
- Test RPC interactions

### 10.3 Backtesting
- Validate strategies against historical data

### 10.4 Simulation
- Inject failures and latency

---

## 11. Deterministic Replay Rules

- All events must be logged
- Replay must produce identical outputs

---

## 12. Failure Handling Rules

- Implement retry logic
- Implement circuit breakers
- Fail safely (no unintended trades)

---

## 13. Observability Rules

- Log all critical events
- Track performance metrics

---

## 14. Deployment Rules

- Use bare metal servers
- Apply CPU pinning
- Optimize OS settings

---

## 15. Validation Checklist

Before deployment, the agent MUST verify:

- Deterministic behavior
- Latency within budget
- No memory leaks
- Risk constraints enforced

---

## 16. Anti-Patterns (Strictly Forbidden)

- Blocking I/O in hot path
- Unbounded memory growth
- Hardcoded secrets
- Ignoring error handling

---

## 17. Continuous Improvement

- Continuously refine models
- Monitor performance metrics
- Adapt to market conditions

---

## 18. Final Directive

The agent must prioritize:
1. Correctness
2. Safety
3. Performance
4. Profitability

In that order.

---

End of Rulebook

