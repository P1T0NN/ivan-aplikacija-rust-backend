-- Store audit events with the timestamp captured when the event was submitted.
CREATE TABLE "auditLogs" (
    "id" UUID NOT NULL DEFAULT gen_random_uuid(),
    "actorId" TEXT NOT NULL,
    "action" TEXT NOT NULL,
    "targetType" TEXT NOT NULL,
    "targetId" TEXT NOT NULL,
    "createdAt" TIMESTAMPTZ NOT NULL,

    CONSTRAINT "auditLogsPkey" PRIMARY KEY ("id")
);
