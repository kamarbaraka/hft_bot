# API Specification – Solana HFT Trading System

---

## 1. Overview

This document defines the **external API layer** for UI clients interacting with the trading system.

### Design Principles
- Low-latency responses
- Stateless APIs
- Deterministic outputs
- Secure access

---

## 2. Protocols

- **Primary:** HTTPS (REST)
- **Streaming:** WebSocket (real-time updates)

Base URL:
```
https://api.trading-system.local
```

---

## 3. Authentication

### Method
- Bearer Token (JWT)

### Header
```
Authorization: Bearer <token>
```

---

## 4. Common Headers

```
Content-Type: application/json
Accept: application/json
X-Request-ID: <uuid>
```

---

## 5. API ENDPOINTS

---

## 5.1 SYSTEM STATUS

### GET /v1/system/status

#### Response
```json
{
  "status": "running",
  "uptime": 123456,
  "latency_ms": 12
}
```

#### Success Codes
- 200 OK

#### Failure Codes
- 500 INTERNAL_ERROR

---

## 5.2 START TRADING

### POST /v1/trading/start

#### Request
```json
{
  "capital": 1000,
  "strategy": "default"
}
```

#### Response
```json
{
  "status": "started"
}
```

#### Success Codes
- 200 OK

#### Failure Codes
- 400 INVALID_REQUEST
- 403 UNAUTHORIZED

---

## 5.3 STOP TRADING

### POST /v1/trading/stop

#### Response
```json
{
  "status": "stopped"
}
```

---

## 5.4 PORTFOLIO

### GET /v1/portfolio

#### Response
```json
{
  "balance": 1200,
  "positions": [
    {
      "token": "SOL",
      "amount": 10,
      "value": 200
    }
  ]
}
```

---

## 5.5 TRADE HISTORY

### GET /v1/trades

#### Response
```json
[
  {
    "id": "tx1",
    "token": "SOL",
    "profit": 10
  }
]
```

---

## 5.6 WITHDRAW

### POST /v1/wallet/withdraw

#### Request
```json
{
  "amount": 100,
  "address": "wallet_address"
}
```

#### Response
```json
{
  "status": "submitted"
}
```

---

## 6. WEBSOCKET API

### Endpoint
```
wss://api.trading-system.local/ws
```

### Events

#### Price Update
```json
{
  "type": "price",
  "token": "SOL",
  "price": 20.5
}
```

#### Trade Update
```json
{
  "type": "trade",
  "status": "executed"
}
```

---

## 7. ERROR FORMAT

```json
{
  "error": {
    "code": "INVALID_REQUEST",
    "message": "Invalid input"
  }
}
```

---

## 8. STATUS CODES

| Code | Meaning |
|------|--------|
| 200 | Success |
| 400 | Bad Request |
| 401 | Unauthorized |
| 403 | Forbidden |
| 500 | Server Error |

---

## 9. COLLECTION (Postman / WSO2)

```json
{
  "info": {
    "name": "Solana HFT API",
    "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
  },
  "item": [
    {
      "name": "System Status",
      "request": {
        "method": "GET",
        "url": "{{base_url}}/v1/system/status"
      }
    },
    {
      "name": "Start Trading",
      "request": {
        "method": "POST",
        "header": [{"key":"Content-Type","value":"application/json"}],
        "body": {
          "mode": "raw",
          "raw": "{ \"capital\": 1000 }"
        },
        "url": "{{base_url}}/v1/trading/start"
      }
    },
    {
      "name": "Stop Trading",
      "request": {
        "method": "POST",
        "url": "{{base_url}}/v1/trading/stop"
      }
    },
    {
      "name": "Portfolio",
      "request": {
        "method": "GET",
        "url": "{{base_url}}/v1/portfolio"
      }
    },
    {
      "name": "Trades",
      "request": {
        "method": "GET",
        "url": "{{base_url}}/v1/trades"
      }
    },
    {
      "name": "Withdraw",
      "request": {
        "method": "POST",
        "header": [{"key":"Content-Type","value":"application/json"}],
        "body": {
          "mode": "raw",
          "raw": "{ \"amount\": 100, \"address\": \"wallet\" }"
        },
        "url": "{{base_url}}/v1/wallet/withdraw"
      }
    }
  ]
}
```

---

End of Document

