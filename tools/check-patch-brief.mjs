#!/usr/bin/env node
import { createInterface } from "node:readline";
import { checkPatchBrief, patchTool } from "./roadfolk-brief-check.mjs";

const MAX_BRIEF = 64 * 1024;
const write = (value) => process.stdout.write(`${JSON.stringify(value)}\n`);

async function runCli() {
  const chunks = [];
  let length = 0;
  try {
    for await (const chunk of process.stdin) {
      length += chunk.length;
      if (length > MAX_BRIEF) throw new Error("Brief too large");
      chunks.push(chunk);
    }
    const result = await checkPatchBrief(JSON.parse(Buffer.concat(chunks).toString("utf8")));
    write(result);
    return result.status === "invalid" ? 2 : 0;
  } catch {
    write({ status: "invalid", error: "Expected one JSON brief within 64 KiB on stdin." });
    return 2;
  }
}

const serverInfo = { name: "roadfolk", version: "1.0.0" };
const versions = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

async function runMcp() {
  const rpcError = (id, code, message) => write({ jsonrpc: "2.0", id, error: { code, message } });
  const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
  for await (const line of lines) {
    if (!line.trim()) continue;
    if (Buffer.byteLength(line) > 2 * MAX_BRIEF) {
      rpcError(null, -32600, "Request too large");
      continue;
    }
    let request;
    try { request = JSON.parse(line); } catch { rpcError(null, -32700, "Parse error"); continue; }
    if (request?.jsonrpc !== "2.0" || typeof request.method !== "string") {
      rpcError(null, -32600, "Invalid request");
      continue;
    }
    if (!Object.hasOwn(request, "id")) continue; // Notifications have no reply.
    const { id, method, params } = request;
    if (typeof id !== "string" && typeof id !== "number") {
      rpcError(null, -32600, "Invalid request ID");
      continue;
    }
    let result;
    switch (method) {
      case "initialize":
        result = {
          protocolVersion: versions.includes(params?.protocolVersion) ? params.protocolVersion : versions[0],
          capabilities: { tools: {} },
          serverInfo,
        };
        break;
      case "ping":
        result = {};
        break;
      case "tools/list":
        result = { tools: [patchTool] };
        break;
      case "tools/call": {
        if (params?.name !== patchTool.name) {
          rpcError(id, -32602, "Unknown tool");
          continue;
        }
        const check = await checkPatchBrief(params.arguments);
        result = { content: [{ type: "text", text: JSON.stringify(check) }], structuredContent: check };
        if (check.status === "invalid") result.isError = true;
        break;
      }
      default:
        rpcError(id, -32601, "Method not found");
        continue;
    }
    write({ jsonrpc: "2.0", id, result });
  }
}

if (process.argv.length === 2) process.exitCode = await runCli();
else if (process.argv.length === 3 && process.argv[2] === "--mcp") await runMcp();
else {
  console.error("Usage: node tools/check-patch-brief.mjs [--mcp]");
  process.exitCode = 2;
}
