import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";
import { checkPatchBrief, patchTool } from "../../tools/roadfolk-brief-check.mjs";

// T3's project MCP injection does not cover Pi; expose the same checker natively.
export default function (pi: ExtensionAPI) {
  pi.registerTool({
    name: patchTool.name,
    label: patchTool.title,
    description: patchTool.description,
    annotations: patchTool.annotations,
    parameters: Type.Unsafe(patchTool.inputSchema),
    async execute(_id, brief, signal, _update, ctx) {
      const details = await checkPatchBrief(brief, { signal, piRegistry: ctx.modelRegistry });
      return { content: [{ type: "text", text: JSON.stringify(details) }], details };
    },
  });
}
