-- The currency an organization records its sales in, picked when it is created. More can be added later.
CREATE TYPE "organizationCurrency" AS ENUM ('USD', 'EUR');

-- Every existing organization gets USD, and so does a new one that doesn't pick a currency.
ALTER TABLE "organization" ADD COLUMN "currency" "organizationCurrency" NOT NULL DEFAULT 'USD';

-- Still the copy of the seller's name from when the sale was recorded, only with a shorter column name.
ALTER TABLE "sale" RENAME COLUMN "userName" TO "name";
