// The Petri language's tool: run a net against a scenario and replay the trace.
import { mountSimulation } from "../simulation.js";

export const mount = (host, context) =>
  mountSimulation(host, context, {
    id: "petri",
    title: "Petri simulation",
    worker: new URL("../../petri-worker.js", import.meta.url),
    files: [
      { name: "model", label: "Model file", pattern: /\.petri$/i },
      { name: "scenario", label: "Scenario file", pattern: /\.scenario\.json$/i },
    ],
    inputs: `<label>End time (ms)<input name="until" type="number" value="20000" min="0" max="3600000" required></label>
        <label>Policy<select name="policy"><option value="first">First enabled</option><option value="seeded">Seeded</option></select></label>
        <label>Seed<input name="seed" type="number" value="0" min="0" max="4294967295" disabled></label>`,
    changed(form) {
      form.elements.seed.disabled = form.elements.policy.value !== "seeded";
    },
    request({ model, scenario }, form) {
      const policy = form.elements.policy.value;
      return {
        type: "run",
        id: 1,
        model,
        scenario,
        until_ms: Number(form.elements.until.value),
        policy,
        seed: policy === "seeded" ? Number(form.elements.seed.value) : 0,
      };
    },
    observed: (trace, current) =>
      (trace.header.language_data?.places ?? []).map(({ id, name }) => [
        name,
        String(current?.marking?.[id] ?? 0),
      ]),
    summarised: (summary) =>
      summary?.marking?.map(({ name, tokens }) => `${name} ${tokens}`).join(", "),
  });
