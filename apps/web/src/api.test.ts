import { afterEach, describe, expect, it, vi } from "vitest";

import {
  DashboardApiError,
  getPartnerBudget,
  getPartnerPlan,
  getPartnerRoute,
  getSnapshotStatus,
  getSnapshotRecent,
  getSnapshotRead,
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

  it("encodes partner planner guardrail query values", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
      new Response(JSON.stringify({ ok: true }), {
        status: 200,
        headers: { "content-type": "application/json" },
      }),
    );

    const guardrails = {
      max_input_tokens: 900,
      reserved_output_tokens: 200,
      tool_context_budget: 300,
      max_context_items: 2,
      max_preview_lines: 1,
    };

    await getPartnerPlan("repo_summary", guardrails);
    await getPartnerBudget("repo_summary", guardrails);
    await getPartnerRoute("repo_summary", guardrails);

    expect(fetchSpy.mock.calls.map(([path]) => path)).toEqual([
      "/api/partner/plan?workflow=repo_summary&max_input_tokens=900&reserved_output_tokens=200&tool_context_budget=300&max_context_items=2&max_preview_lines=1",
      "/api/partner/budget?workflow=repo_summary&max_input_tokens=900&reserved_output_tokens=200&tool_context_budget=300&max_context_items=2&max_preview_lines=1",
      "/api/partner/route?workflow=repo_summary&max_input_tokens=900&reserved_output_tokens=200&tool_context_budget=300&max_context_items=2&max_preview_lines=1",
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

  it("calls snapshot status endpoint", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
      new Response(
        JSON.stringify({
          total_snapshots: 5,
          retained_limit: 150,
          total_source_bytes: 1000,
          total_response_bytes: 2000,
          total_compact_json_bytes: 500,
          oldest_created_at: "2026-05-01T00:00:00Z",
          newest_created_at: "2026-05-10T00:00:00Z",
          generated_at: "2026-05-10T10:00:00Z",
        }),
        {
          status: 200,
          headers: { "content-type": "application/json" },
        },
      ),
    );

    const result = await getSnapshotStatus();
    expect(result.total_snapshots).toBe(5);
    expect(fetchSpy).toHaveBeenCalledWith("/api/tools/snapshots/status", expect.any(Object));
  });

  it("calls snapshot recent endpoint with default limit", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
      new Response(
        JSON.stringify({
          ok: true,
          snapshots: [],
          count: 0,
        }),
        {
          status: 200,
          headers: { "content-type": "application/json" },
        },
      ),
    );

    await getSnapshotRecent();
    expect(fetchSpy).toHaveBeenCalledWith("/api/tools/snapshots/recent", expect.any(Object));
  });

  it("calls snapshot recent endpoint with specified limit", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
      new Response(
        JSON.stringify({
          ok: true,
          snapshots: [],
          count: 0,
        }),
        {
          status: 200,
          headers: { "content-type": "application/json" },
        },
      ),
    );

    await getSnapshotRecent(5);
    expect(fetchSpy).toHaveBeenCalledWith("/api/tools/snapshots/recent?limit=5", expect.any(Object));
  });

  it("calls snapshot read endpoint with URL-encoded id", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation(async () =>
      new Response(
        JSON.stringify({
          id: "abc/123",
          tool_id: "tool1",
          created_at: "2026-05-10T10:00:00Z",
          read_mode: "snapshot",
          read_stability_note: "snapshot note",
          resource_mode: "snapshot",
          source_bytes: 100,
          response_bytes: 200,
          compact_json_bytes: 150,
          snapshot_uri: "uri",
          live_uri: "live_uri",
          compact_result: {},
        }),
        {
          status: 200,
          headers: { "content-type": "application/json" },
        },
      ),
    );

    await getSnapshotRead("abc/123");
    expect(fetchSpy).toHaveBeenCalledWith("/api/tools/snapshots/read?id=abc%2F123", expect.any(Object));
  });

  it("surfaces snapshot read errors for missing id", async () => {
    vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response(JSON.stringify({ error: "snapshot not found" }), {
        status: 404,
        headers: { "content-type": "application/json" },
      }),
    );

    await expect(getSnapshotRead("missing-id")).rejects.toMatchObject({
      name: "DashboardApiError",
      message: "snapshot not found",
      status: 404,
    });
  });
});
