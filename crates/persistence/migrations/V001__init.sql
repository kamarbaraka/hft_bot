-- V001__init.sql

CREATE TABLE IF NOT EXISTS sessions (
    id UUID PRIMARY KEY,
    start_time TIMESTAMP WITH TIME ZONE NOT NULL,
    end_time TIMESTAMP WITH TIME ZONE,
    synced BOOLEAN DEFAULT FALSE
);

CREATE TABLE IF NOT EXISTS signals (
    id SERIAL PRIMARY KEY,
    session_id UUID REFERENCES sessions(id),
    ts BIGINT NOT NULL,
    symbol INT NOT NULL,
    action TEXT NOT NULL,
    score DOUBLE PRECISION NOT NULL,
    size_frac DOUBLE PRECISION NOT NULL
);

CREATE TABLE IF NOT EXISTS trades (
    id SERIAL PRIMARY KEY,
    session_id UUID REFERENCES sessions(id),
    symbol INT NOT NULL,
    ts BIGINT NOT NULL,
    action TEXT NOT NULL,
    state TEXT NOT NULL,
    signature TEXT,
    retried INT NOT NULL
);

CREATE INDEX idx_signals_session_id ON signals(session_id);
CREATE INDEX idx_trades_session_id ON trades(session_id);
CREATE INDEX idx_signals_symbol ON signals(symbol);
CREATE INDEX idx_trades_symbol ON trades(symbol);
