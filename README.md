# Solana High-Frequency Trading (HFT) System

A production-grade, low-latency high-frequency trading system built in Rust, optimized for the Solana blockchain. This system integrates real-time market data ingestion, risk management, trade execution, and comprehensive observability into a cohesive, high-concurrency architecture.

## 1. Project Definition

### Overview
The Solana HFT System is designed for ultra-low latency trade signal processing and execution. It employs a modular architecture where each component operates as an independent engine, communicating via high-speed channels to ensure deterministic behavior and minimal overhead.

### System Goals
- **Latency**: Sub-millisecond internal processing time for risk evaluation and trade submission.
- **Reliability**: Multi-RPC failover and state persistence to ensure trading continuity.
- **Scalability**: Capable of handling thousands of symbols and concurrent execution threads.

### Key Capabilities
- **Real-time Trading**: Async execution pipeline with idempotency caching.
- **Failover Handling**: Intelligent RPC pool with health checks and automatic failover.
- **High Concurrency**: Lock-free data structures and actor-based engine model.
- **Modular Design**: Decoupled modules for Networking, Execution, Risk, Wallet, and API.

### Architecture Summary
1.  **Market Data**: Ingests price feeds and updates internal state.
2.  **Signal/Strategy**: Generates trade decisions based on technical indicators.
3.  **Risk Engine**: Validates decisions against circuit breakers and exposure limits.
4.  **Execution Engine**: Manages the trade lifecycle, from signing to RPC confirmation.
5.  **Networking**: Manages RPC connections and provides failover.
6.  **Wallet**: Handles private key management, signing, and balance tracking.
7.  **Persistence**: Dual-layer storage (Local Append-only Logs + PostgreSQL).
8.  **API Layer**: REST and WebSocket interfaces for external control and monitoring.

---

## 2. Prerequisites

### System Requirements
- **OS**: Linux (Ubuntu 22.04+ recommended for kernel tuning).
- **CPU**: 8+ Cores (High clock speed preferred for signal processing).
- **RAM**: 16GB+ (ECC recommended for production).
- **Disk**: NVMe SSD (Low-latency I/O for persistence logs).

### Software Dependencies
- **Rust**: 1.75+ (Stable toolchain).
- **PostgreSQL**: 14+ (For long-term trade persistence).
- **Docker**: Optional (For containerized deployment).

### Installation Instructions
```bash
# 1. Clone the repository
git clone https://github.com/your-repo/solana-hft-bot.git
cd hft_bot

# 2. Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# 3. Install System Dependencies (Ubuntu)
sudo apt update && sudo apt install -y pkg-config libssl-dev postgresql

# 4. Set up the database
sudo -u postgres psql -c "CREATE DATABASE hft_bot;"
sudo -u postgres psql -d hft_bot -f crates/persistence/migrations/V001__init.sql
```

---

## 3. Hosting System Preparation & Optimization

To achieve HFT-grade performance, the host machine must be tuned:

### Kernel & Network Tuning
Edit `/etc/sysctl.conf` and apply `sysctl -p`:
```ini
# Increase max file descriptors
fs.file-max = 2097152

# TCP Optimization for low latency
net.core.rmem_max = 16777216
net.core.wmem_max = 16777216
net.ipv4.tcp_rmem = 4096 87380 16777216
net.ipv4.tcp_wmem = 4096 65536 16777216
net.ipv4.tcp_low_latency = 1
net.ipv4.tcp_slow_start_after_idle = 0
net.ipv4.tcp_no_metrics_save = 1
net.core.netdev_max_backlog = 5000
```

### File Descriptor Limits
Edit `/etc/security/limits.conf`:
```text
* soft nofile 1048576
* hard nofile 1048576
```

### CPU Performance Tuning
Disable CPU frequency scaling:
```bash
sudo apt install cpufrequtils
sudo cpufreq-set -g performance
```

---

## 4. Environment Variables

Create a `.env` file in the root directory based on `.env.example`.

| Category | Variable | Description | Example |
| :--- | :--- | :--- | :--- |
| **API** | `API_HOST` | Host for the REST/WS server | `0.0.0.0` |
| | `API_PORT` | Port for the REST/WS server | `8080` |
| **Auth** | `JWT_SECRET` | Secret for HS256 JWT validation | `your_secret` |
| **Networking**| `NETWORKING_RPC_ENDPOINTS`| Comma-separated RPC URLs | `https://api.mainnet...`|
| | `NETWORKING_MAX_RETRIES` | Max retries per RPC request | `3` |
| **Risk** | `RISK_MAX_POS_SIZE_PCT` | Max size per trade (fraction) | `0.1` |
| | `RISK_CIRCUIT_BREAKER_DRAWDOWN_PCT`| Halt trading at drawdown % | `0.1` |
| **Wallet** | `WALLET_PRIVATE_KEY` | Base58 encoded Solana key | `5M9qv...` |
| **Persistence**| `DATABASE_URL` | PostgreSQL connection string | `postgres://...` |
| **Observability**| `OBSERVABILITY_LOG_FORMAT`| Log format (`json` or `text`) | `json` |

---

## 5. Build / Compile Process

### Development Build
```bash
cargo build --workspace
```

### Production Build
Optimized for performance with LTO and codegen units tuning.
```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release --workspace
```
**Artifacts**: Binaries are located in `target/release/`.
- `api_server`: The main REST/WebSocket interface.
- `performance_suite`: Load testing and benchmarking tool.

---

## 6. Testing

### 6.1 Unit Testing
Validates individual module logic (Risk math, JWT parsing, etc.).
```bash
cargo test --lib
```

### 6.2 Integration Testing
Validates multi-module workflows and API connectivity.
```bash
cargo test -p hft_api --test api_integration -- --test-threads=1
```

### 6.3 Performance Testing
**Benchmarking**: Micro-benchmarks for latency-critical paths.
```bash
cargo bench -p hft_performance
```
**Load Testing**: Simulates high concurrency trading.
```bash
cargo run --release -p hft_performance --bin performance_suite
```
*Expected Outcome*: JSON report with p95/p99 latencies and throughput (TPS).

---

## 7. Deployment Process

1.  **Build**: Run the production build command.
2.  **Environment**: Ensure `.env` is populated with production keys and RPCs.
3.  **Database**: Run migrations using the provided SQL script.
4.  **Execute**:
    ```bash
    ./target/release/api_server
    ```
### Docker Deployment
```bash
docker build -t hft-bot .
docker run --env-file .env -p 8080:8080 hft-bot
```

---

## 8. API Usage

### REST Endpoints
All endpoints require a `Authorization: Bearer <JWT>` header.

#### 1. System Status
`GET /v1/system/status`
- **Response**: `{"status":"running","uptime":3600,"latency_ms":0}`

#### 2. Start Trading
`POST /v1/trading/start`
- **Payload**: `{"capital": 1000.0, "strategy": "default"}`
- **Response**: `{"status":"started"}`

#### 3. Stop Trading
`POST /v1/trading/stop`
- **Response**: `{"status":"stopped"}`

#### 4. Portfolio
`GET /v1/portfolio`
- **Response**: `{"balance":1000.0,"positions":[{"token":"SOL","amount":10.0,"value":1000.0}]}`

---

## 9. WebSocket Usage

Connect to `ws://<host>:<port>/ws` to receive real-time updates.

### Event Types
- **Price Updates**: `{"type":"price","token":"SOL","price":100.5}`
- **Trade Updates**: `{"type":"trade","status":"confirmed"}`

---

## 10. Observability

### Metrics
The system exposes metrics via structured logs:
- `risk.latency`: Time taken for risk evaluation (us).
- `exec.latency`: Time taken for trade execution (us).
- `exec.submitted`: Counter for trades sent to RPC.

### Logging
Structured JSON logs include `request_id` (propagated via `X-Request-ID` header) for end-to-end tracing.

---

## 11. Security

- **JWT Authentication**: All API access is secured via HS256 JWTs.
- **Sensitive Data**: Private keys are loaded from environment variables and never logged.
- **Input Validation**: Strict JSON schema validation for all API payloads.
- **Risk Circuit Breakers**: Automatic halting of trading on excessive drawdown or exposure.

---

## 12. Performance Optimization

- **Lock Minimization**: Uses `DashMap` and `crossbeam-queue` for high-concurrency access.
- **Async Execution**: Fully powered by `tokio` for non-blocking I/O.
- **Connection Pooling**: `reqwest` client with connection reuse for RPC calls.
- **Memory Efficiency**: Minimal allocations in the hot path using pre-allocated buffers.

---

## 13. Final Validation Checklist

- [ ] **System**: Engines spawn and maintain heartbeats.
- [ ] **Performance**: p99 risk latency < 500us.
- [ ] **Security**: 401 Unauthorized returned for missing/invalid JWT.
- [ ] **Quality**: `cargo clippy` and `cargo fmt` passing with zero warnings.
- [ ] **Persistence**: Events are logged to `./data/sessions` and syncable to PostgreSQL.

## Authentication

### Environment
- JWT_SECRET: HS256 signing secret
- JWT_EXPIRATION_SECONDS: Token lifetime in seconds
- JWT_ISSUER: Issuer claim
- JWT_AUDIENCE: Audience claim
- SESSION_TTL_SECONDS: Session lifetime in seconds
- PASSWORD_HASH_COST: Argon2 cost factor
- API_KEY_LENGTH, API_SECRET_LENGTH: API credentials length
- RESET_TOKEN_EXPIRY_SECONDS, RESET_TOKEN_LENGTH
- DATABASE_URL: Postgres DSN

### Migrations
- Apply schema:
  - psql "$DATABASE_URL" -f crates/persistence/migrations/V002__auth.sql

### Endpoints
- POST /v1/auth/register
  - Request: {"email":"user@example.com","password":"StrongPassword123!"}
  - Response 201: {"user_id":"uuid","api_key":"...","api_secret":"..."}
- POST /v1/auth/token
  - Request: {"api_key":"...","secret":"..."}
  - Response 200: {"access_token":"jwt","expires_in":3600,"token_type":"Bearer"}
- POST /v1/auth/revoke
  - Headers: Authorization: Bearer <jwt>
  - Response 200: {"status":"revoked"}
  - Ownership enforced: only the token owner can revoke
- POST /v1/auth/rotate-secret
  - Headers: Authorization: Bearer <jwt>
  - Response 200: {"api_key":"...","api_secret":"new_secret"}
- POST /v1/auth/change-password
  - Headers: Authorization: Bearer <jwt>
  - Request: {"current_password":"OldPassword123!","new_password":"NewPassword456!"}
  - Response 200: {"status":"password_updated"}
- POST /v1/auth/forgot-password
  - Request: {"email":"user@example.com"}
  - Response 200: {"status":"if_account_exists_email_sent"}
- POST /v1/auth/reset-password
  - Request: {"token":"reset_token","new_password":"NewPassword456!"}
  - Response 200: {"status":"password_reset_success"}

### Error Format
- {"error":{"code":"ERROR_CODE","message":"Human readable message"}}

### Examples
- Register
  - curl -X POST http://localhost:8080/v1/auth/register -H "Content-Type: application/json" -d '{"email":"user@example.com","password":"StrongPassword123!"}'
- Login
  - curl -X POST http://localhost:8080/v1/auth/token -H "Content-Type: application/json" -d '{"api_key":"key","secret":"secret"}'
- Revoke (ownership enforced)
  - curl -X POST http://localhost:8080/v1/auth/revoke -H "Authorization: Bearer <token>"

## Author

- Name: Samson Kahindi Baraka
- Email: kbhacksandsolutions@gmail.com
- LinkedIn: https://www.linkedin.com/in/samson-baraka
- GitHub: https://github.com/kamarbaraka
