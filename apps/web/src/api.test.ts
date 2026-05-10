import { afterEach, describe, expect, it, vi } from "vitest";

import {
  DashboardApiError,
  getPartnerBudget,
  getPartnerPlan,
  getPartnerRoute,
  getStatus,
  postCacheRefresh,
} from "./api";
import type { WorkflowId } from "./types";

describe("dashboard api client error handling", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("handles non-JSON error response body", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response("plain failure body", {
        status: 500,
        headers: { "content-type": "text/plain" },
      }),
    );

    await expect(postCacheRefresh()).rejects.toMatchObject({
      name: "DashboardApiError",
      message: "plain failure body",
      status: 500,
    });
  });

  it("handles JSON error response and redacts/caps message", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response(
        JSON.stringify({
          error: `SECRET_SHOULD_NOT_APPEAR-${"x".repeat(400)}`,
        }),
        {
          status: 500,
          headers: { "content-type": "application/json" },
        },
      ),
    );

    await expect(getStatus()).rejects.toSatisfy((error: unknown) => {
      if (!(error instanceof DashboardApiError)) {
        return false;
      }
      expect(error.status).toBe(500);
      expect(error.message).toContain("[REDACTED]");
      expect(error.message).not.toContain("SECRET_SHOULD_NOT_APPEAR");
      expect(error.message.length).toBeLessThanOrEqual(223);
      return true;
    });
  });

  it("handles network failure with compact redacted message", async () => {
    vi.spyOn(globalThis, "fetch").mockRejectedValue(
      new Error(`network failed with sk-test_secretvalue123456-${"z".repeat(400)}`),
    );

    await expect(getStatus()).rejects.toSatisfy((error: unknown) => {
      if (!(error instanceof DashboardApiError)) {
        return false;
      }
      expect(error.status).toBeUndefined();
      expect(error.message).toContain("[REDACTED]");
      expect(error.message).not.toContain("sk-test_secretvalue123456");
      expect(error.message.length).toBeLessThanOrEqual(223);
      return true;
    });
  });

  it("handles invalid JSON success response with clean error", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response("not-json", {
        status: 200,
        headers: { "content-type": "application/json" },
      }),
    );

    await expect(getStatus()).rejects.toMatchObject({
      name: "DashboardApiError",
      message: "invalid JSON response",
      status: 200,
    });
  });

  it("requests partner readiness endpoints with workflow query", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
      new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      }),
    );

    await getPartnerPlan("repo_summary");
    await getPartnerBudget("repo_summary");
    await getPartnerRoute("repo_summary");

    expect(fetchSpy.mock.calls.map(([path]) => path)).toEqual([
      "/api/partner/plan?workflow=repo_summary",
      "/api/partner/budget?workflow=repo_summary",
      "/api/partner/route?workflow=repo_summary",
    ]);
  });

  it("encodes partner workflow query values", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
      new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      }),
    );

    const weirdWorkflow = "docs consistency/check" as unknown as WorkflowId;

    await getPartnerPlan(weirdWorkflow);
    await getPartnerBudget(weirdWorkflow);
    await getPartnerRoute(weirdWorkflow);

    expect(fetchSpy.mock.calls.map(([path]) => path)).toEqual([
      "/api/partner/plan?workflow=docs%20consistency%2Fcheck",
      "/api/partner/budget?workflow=docs%20consistency%2Fcheck",
      "/api/partner/route?workflow=docs%20consistency%2Fcheck",
    ]);
  });

  it("surfaces partner readiness request errors", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response(JSON.stringify({ error: "partner route failed" }), {
        status: 500,
        headers: { "content-type": "application/json" },
      }),
    );

    await expect(getPartnerRoute("repo_summary")).rejects.toMatchObject({
      name: "DashboardApiError",
      message: "partner route failed",
      status: 500,
    });
  });
});
