-- Preserve whole spendable tokens without rounding fractional balances up.
ALTER TABLE "ratelimitBucket"
    ALTER COLUMN "tokens" TYPE INTEGER USING trunc("tokens")::integer;
