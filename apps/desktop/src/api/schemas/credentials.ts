import { z } from "zod";
import { modelHealthRecoverySchema } from "./modelHealthRecovery";
import { credentialTestAssessmentSchema } from "./credentialTests";

import type {
  ConsoleCredentialArchivePurgeResponse,
  ConsoleCredentialPoolAutomationResponse,
  ConsoleCredentialPoolAutomationRunResponse,
  ConsoleCredentialProbeResponse,
  ConsoleCredentialRefillRequestResponse,
  ConsoleCredentialRefillResponse,
  ConsoleGeminiAuthSessionResponse,
  ConsoleProviderCredentialInventoryResponse,
  ConsoleProviderProbeResponse,
} from "../contracts";

const consoleProviderQuotaWindowSchema = z.object({
  key: z.string().min(1),
  label: z.string().min(1),
  usedPercent: z.number().nullable(),
  remainingRatio: z.number().nullable(),
  limitWindowSeconds: z.number().int().nullable(),
  resetAt: z.string().nullable(),
  resetAfterSeconds: z.number().int().nullable(),
});

const consoleProviderQuotaSchema = z.object({
  providerAccountId: z.string().min(1),
  providerCredentialId: z.string().nullable(),
  providerType: z.string().min(1),
  source: z.string().min(1),
  status: z.string().min(1),
  ready: z.boolean(),
  checkedAt: z.string().min(1),
  nextCheckAt: z.string().min(1),
  nextResetAt: z.string().nullable(),
  planType: z.string().nullable(),
  representativeClaim: z.string().nullable(),
  windows: z.array(consoleProviderQuotaWindowSchema),
  error: z.string().nullable(),
  rawData: z.unknown(),
});

export const consoleProviderCredentialInventoryResponseSchema: z.ZodType<ConsoleProviderCredentialInventoryResponse> =
  z.object({
    credentials: z.array(
      z.object({
        id: z.string().min(1),
        providerAccountId: z.string().min(1),
        label: z.string().min(1),
        status: z.string().min(1),
        credential: z.record(z.string(), z.unknown()),
        sourceKind: z.string(),
        sourcePath: z.string().nullable(),
        syncMode: z.string(),
        syncState: z.string(),
        providerQuota: consoleProviderQuotaSchema.nullable(),
      }),
    ),
  });

const consoleCredentialPoolAutomationProviderSchema = z.object({
  providerId: z.string().min(1),
  providerLabel: z.string().min(1),
  targetSize: z.number().int().positive(),
  credentialCount: z.number().int().nonnegative(),
  activeCredentialCount: z.number().int().nonnegative(),
  autoRefillEnabled: z.boolean(),
  autoPruneEnabled: z.boolean(),
  permanentDeleteEnabled: z.boolean(),
  driverId: z.string().min(1).nullable(),
  driverMode: z.enum(["script", "http"]).nullable(),
  driverConfigured: z.boolean(),
  state: z.enum(["disabled", "not_configured", "idle", "running", "succeeded", "failed"]),
  lastRunAt: z.string().nullable(),
  nextRunAt: z.string().nullable(),
  lastAction: z.string().nullable(),
  createdCount: z.number().int().nonnegative(),
  prunedCount: z.number().int().nonnegative(),
  message: z.string().nullable(),
  revisionId: z.string().nullable(),
});

export const consoleCredentialPoolAutomationResponseSchema: z.ZodType<ConsoleCredentialPoolAutomationResponse> =
  z.object({
    automation: z.object({
      enabled: z.boolean(),
      intervalSeconds: z.number().int().positive(),
      drivers: z.array(
        z.object({
          id: z.string().min(1),
          mode: z.enum(["script", "http"]),
          providerIds: z.array(z.string().min(1)),
        }),
      ),
      providers: z.array(consoleCredentialPoolAutomationProviderSchema),
      revisionId: z.string().min(1),
    }),
  });

export const consoleCredentialPoolAutomationRunResponseSchema: z.ZodType<ConsoleCredentialPoolAutomationRunResponse> =
  z.object({ provider: consoleCredentialPoolAutomationProviderSchema });

export const consoleCredentialArchivePurgeResponseSchema: z.ZodType<ConsoleCredentialArchivePurgeResponse> =
  z.object({ purgedCount: z.number().int().nonnegative() });

const consoleCredentialRefillTaskStateSchema = z.enum([
  "pending",
  "claimed",
  "succeeded",
  "failed",
]);

const consoleCredentialRefillTaskSchema = z.object({
  id: z.string().min(1),
  providerId: z.string().min(1),
  providerLabel: z.string().min(1),
  trigger: z.enum(["notification", "inquiry", "user_requested"]),
  state: consoleCredentialRefillTaskStateSchema,
  requestedCount: z.number().int().positive(),
  targetSize: z.number().int().positive(),
  activeCredentialCount: z.number().int().nonnegative(),
  routeRevision: z.string().min(1),
  createdAt: z.string().min(1),
  updatedAt: z.string().min(1),
  workerId: z.string().min(1).nullable(),
  leaseUntil: z.string().min(1).nullable(),
  attempt: z.number().int().nonnegative(),
  deliveryMode: z.enum(["folder_sync", "gateway_pull", "direct_callback"]).nullable(),
  createdCount: z.number().int().nonnegative(),
  message: z.string().nullable(),
  revisionId: z.string().nullable(),
});

export const consoleCredentialRefillResponseSchema: z.ZodType<ConsoleCredentialRefillResponse> =
  z.object({
    refill: z.object({
      enabled: z.boolean(),
      streamKey: z.string().min(1).nullable(),
      storageBackend: z.enum(["sqlite", "redis"]).optional(),
      notificationIntervalSeconds: z.number().int().positive(),
      defaultLeaseSeconds: z.number().int().positive(),
      maxLeaseSeconds: z.number().int().positive(),
      revisionId: z.string().min(1),
      providers: z.array(
        z.object({
          providerId: z.string().min(1),
          providerLabel: z.string().min(1),
          targetSize: z.number().int().positive(),
          credentialCount: z.number().int().nonnegative(),
          activeCredentialCount: z.number().int().nonnegative(),
          deficit: z.number().int().nonnegative(),
          needsRefill: z.boolean(),
          autoRefillEnabled: z.boolean(),
          directDriverConfigured: z.boolean(),
          notificationEnabled: z.boolean(),
          inquiryEnabled: z.boolean(),
          userRequestEnabled: z.boolean(),
          outstandingTaskId: z.string().min(1).nullable(),
          outstandingTaskState: consoleCredentialRefillTaskStateSchema.nullable(),
          notificationApi: z.string().min(1),
          inquiryApi: z.string().min(1),
          credentialStoragePath: z.string().min(1).nullable(),
          storagePasswordConfigured: z.boolean(),
          archiveStoragePath: z.string().min(1).nullable(),
          archivedCredentialCount: z.number().int().nonnegative().nullable(),
          archiveStorageError: z.string().nullable().optional(),
          archivePurgeSupported: z.boolean().optional(),
          archivePurgeUnsupportedReason: z.string().nullable().optional(),
          storageAuthConfigured: z.boolean().optional(),
          archiveAuthConfigured: z.boolean().optional(),
          permanentDeleteEnabled: z.boolean(),
          revisionId: z.string().min(1),
        }),
      ),
      recentTasks: z.array(consoleCredentialRefillTaskSchema),
    }),
  });

export const consoleCredentialRefillRequestResponseSchema: z.ZodType<ConsoleCredentialRefillRequestResponse> =
  z.object({
    task: consoleCredentialRefillTaskSchema,
    created: z.boolean(),
  });

const flowBalance = z.string().regex(/^(0|[1-9][0-9]{0,19})$/);
const flowId = z.guid().refine(id => id !== "00000000-0000-0000-0000-000000000000");
const flowVideoSpec = z.strictObject({
  mode: z.enum(["text", "first_frame", "first_last_frame", "reference", "extend", "edit", "upscale"]),
  durationSeconds: z.number().int().min(3).max(15).optional(),
  resolution: z.enum(["360p", "720p", "1080p", "4K"]),
  orientations: z.array(z.enum(["landscape", "portrait"])).min(1).max(2)
    .refine(rows => new Set(rows).size === rows.length),
}).refine(spec => (spec.mode === "edit" || spec.mode === "upscale") === (spec.durationSeconds === undefined));
const flowCatalog = z.object({
  kind: z.literal("models"),
  available: flowBalance,
  families: z.array(z.object({
    kind: z.enum(["image", "video"]),
    title: z.string().min(1).max(128),
    enabled: z.boolean().optional(),
    variants: z.array(z.object({
      id: z.string().regex(/^[A-Za-z0-9_.:=-]{1,128}$/),
      credits: z.number().int().nonnegative().max(4294967295).optional(),
      videoSpec: flowVideoSpec.optional(),
    })).min(1).max(512),
  }).refine(row => row.kind === "video" || row.variants.every(item => !item.videoSpec)))
    .min(1).max(64).refine(rows => rows.reduce((n, row) => n + row.variants.length, 0) <= 512),
});

const consoleCredentialProbeResultSchema = z.object({
  flowWeb: z.discriminatedUnion("kind", [
    flowCatalog,
    z.object({
      kind: z.literal("credits"),
      available: flowBalance,
      resetAt: z.iso.datetime().optional(),
    }),
    z.object({
      kind: z.literal("projects"),
      projects: z.array(z.object({ id: flowId, title: z.string().min(1).max(256).optional() })).max(50),
      truncated: z.boolean(),
    }),
    z.strictObject({
      kind: z.literal("videos"),
      projectId: flowId,
      videos: z.array(z.strictObject({
        mediaId: flowId,
        status: z.enum(["running", "completed", "failed", "unknown"]),
        createdAt: z.iso.datetime().optional(),
      })).max(50).refine(rows => new Set(rows.map(row => row.mediaId.toLowerCase())).size === rows.length),
      truncated: z.boolean(),
    }),
  ]).optional(),
  healthRecovery: modelHealthRecoverySchema.optional(),
  assessment: credentialTestAssessmentSchema.optional(),
  credentialId: z.string().min(1),
  providerId: z.string().min(1),
  probePoint: z.string().min(1),
  status: z.enum(["passed", "failed", "unsupported"]),
  message: z.string().min(1),
  checkedAt: z.string().min(1),
});

export const consoleCredentialProbeResponseSchema: z.ZodType<ConsoleCredentialProbeResponse> =
  z.object({ result: consoleCredentialProbeResultSchema });

export const consoleProviderProbeResponseSchema: z.ZodType<ConsoleProviderProbeResponse> =
  z.object({
    result: z.object({
      truncated: z.boolean().optional(),
      providerId: z.string().min(1),
      status: z.enum(["passed", "failed", "unsupported"]),
      message: z.string().min(1),
      checkedAt: z.string().min(1),
      totalCount: z.number().int().nonnegative(),
      passedCount: z.number().int().nonnegative(),
      failedCount: z.number().int().nonnegative(),
      unsupportedCount: z.number().int().nonnegative(),
      results: z.array(consoleCredentialProbeResultSchema),
    }),
  });

const consoleGeminiAuthSecretEditSchema = z.object({
  field: z.enum(["api_key", "auth_token", "headers/Cookie"]),
  operation: z.literal("replace"),
  value: z.string().min(1),
});

const consoleGeminiGeneratedCredentialDraftSchema = z.object({
  providerId: z.string().min(1),
  credential: z.record(z.string(), z.unknown()),
  secretEdits: z.array(consoleGeminiAuthSecretEditSchema),
});

export const consoleGeminiAuthSessionResponseSchema: z.ZodType<ConsoleGeminiAuthSessionResponse> =
  z.object({
    session: z.object({
      id: z.string().min(1),
      targetFamily: z.enum([
        "gemini-canvas",
        "gemini-canvas-chat",
        "gemini-business",
        "gemini-web",
        "aistudio-web",
        "flowmusic-web",
        "flow-web",
        "stitch-web",
      ]),
      providerId: z.string().min(1),
      status: z.enum(["pending", "waiting_user", "succeeded", "failed"]),
      message: z.string().min(1),
      createdAt: z.string().min(1),
      updatedAt: z.string().min(1),
      generatedDrafts: z.array(consoleGeminiGeneratedCredentialDraftSchema),
      browserMode: z.literal("system").optional(),
    }),
  });
