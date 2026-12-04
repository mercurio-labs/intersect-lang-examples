// The Stopwatch language's tool: run a command script and replay the trace.
import { mountSimulation } from "../simulation.js";

export const mount = (host, context) =>
  mountSimulation(host, context, {
    id: "stopwatch",
    title: "Stopwatch simulation",
    worker: new URL("../../stopwatch-worker.js", import.meta.url),
    files: [{ name: "model", label: "Command file", pattern: /\.watch$/i }],
    request: ({ model }) => ({ text: model }),
    observed: (_trace, current) => [
      ["State", current?.state ?? "—"],
      [
        "Elapsed",
        current?.elapsed_ms === undefined ? "—" : `${current.elapsed_ms} ms`,
      ],
    ],
    summarised: (summary) =>
      `${summary?.state ?? ""} · ${summary?.elapsed_ms ?? 0} ms elapsed`,
  });
