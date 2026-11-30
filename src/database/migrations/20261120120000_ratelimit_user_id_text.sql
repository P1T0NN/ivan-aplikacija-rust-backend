-- Better Auth's "user"."id" is TEXT (not UUID), so the user id stored on a bucket is TEXT too.
ALTER TABLE "ratelimitBucket" ALTER COLUMN "userId" TYPE TEXT;
