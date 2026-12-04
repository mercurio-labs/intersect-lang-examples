// The simulation screen two example languages share as their tool: choose the
// project's files, run them in the language's worker, and replay the trace it
// records. What differs between languages is given in `screen`:
//
//   id          names the downloaded trace
//   title       the heading
//   worker      the address of the worker that runs the language
//   files       the project files to choose: { name, label, pattern }
//   inputs      markup for further inputs, if any
//   changed     called with the form when an input changes, if given
//   request     ({ name: text of the chosen file }, form) -> the worker's request
//   observed    (trace, observation) -> [label, value] pairs shown while replaying
//   summarised  (summary) -> text for the status line
//
// The page that mounts the tool gives it a place and a context with
// `getDocuments()`, and calls `refresh`, `invalidate` and `dispose`.

const eventLabels = {
  run_start: "Run started",
  event_delivered: "Event delivered",
  input_rejected: "Input rejected",
  step_fired: "Step fired",
  time_advanced: "Time advanced",
  run_end: "Run ended",
};

const stylesheet = new URL("./simulation.css", import.meta.url).href;

function style() {
  if ([...document.styleSheets].some((sheet) => sheet.href === stylesheet))
    return;
  const link = document.createElement("link");
  link.rel = "stylesheet";
  link.href = stylesheet;
  document.head.append(link);
}

export function mountSimulation(host, { getDocuments }, screen) {
  style();
  host.innerHTML = `<header class="project-tool-header"><div><h2></h2>
    <p>Run the current project buffers and replay the recorded observations.</p></div></header>
    <form class="project-tool-inputs" aria-label="Simulation inputs">
      <span data-files hidden></span>
      ${screen.inputs ?? ""}
      <button type="submit" class="small-button">Run simulation</button>
      <button type="button" data-cancel hidden>Cancel run</button>
    </form>
    <p class="project-tool-status" role="status" data-run-status>Ready.</p>
    <ul class="project-tool-diagnostics" data-run-diagnostics hidden></ul>
    <section class="project-trace" aria-label="Trace replay" hidden>
      <header class="project-tool-header"><h3>Trace replay</h3><button type="button" data-download>Download trace</button></header>
      <div class="project-tool-inputs"><button type="button" data-play>Play replay</button>
        <button type="button" data-step>Step forward</button>
        <label class="trace-position">Trace position<input type="range" name="position" min="0" value="0" step="1"></label></div>
      <p role="status" data-clock></p><dl class="trace-observation"></dl>
      <table class="trace-events"><thead><tr><th scope="col">Time (ms)</th><th scope="col">Event</th></tr></thead><tbody></tbody></table>
    </section>`;
  host.querySelector("h2").textContent = screen.title;
  const form = host.querySelector("form");
  // One chooser for each file the language runs, ahead of its other inputs.
  const choosers = screen.files.map(({ name, label, pattern }) => {
    const select = document.createElement("select");
    select.name = name;
    select.required = true;
    const wrapper = document.createElement("label");
    wrapper.append(label, select);
    return { select, pattern, wrapper };
  });
  form
    .querySelector("[data-files]")
    .replaceWith(...choosers.map(({ wrapper }) => wrapper));
  const run = form.querySelector("[type=submit]");
  const cancel = form.querySelector("[data-cancel]");
  const status = host.querySelector("[data-run-status]");
  const diagnostics = host.querySelector("[data-run-diagnostics]");
  const replay = host.querySelector(".project-trace");
  const play = replay.querySelector("[data-play]");
  const step = replay.querySelector("[data-step]");
  const position = replay.querySelector("[name=position]");
  const clock = replay.querySelector("[data-clock]");
  const observation = replay.querySelector(".trace-observation");
  const events = replay.querySelector("tbody");

  let worker;
  let watchdog;
  let playback;
  let trace;
  let snapshots = [];
  let cursor = 0;

  function refresh() {
    const documents = getDocuments();
    for (const { select, pattern } of choosers) {
      const previous = select.value;
      const options = documents
        .filter((doc) => pattern.test(doc.path))
        .map((doc) => new Option(doc.path, doc.uri));
      select.replaceChildren(...options);
      if (options.some((option) => option.value === previous))
        select.value = previous;
    }
    run.disabled = !!worker || choosers.some(({ select }) => !select.value);
  }
  function pause() {
    clearInterval(playback);
    playback = undefined;
    play.textContent = "Play replay";
  }
  function finish() {
    clearTimeout(watchdog);
    worker?.terminate();
    worker = undefined;
    cancel.hidden = true;
    refresh();
  }
  function invalidate() {
    pause();
    finish();
    diagnostics.hidden = true;
    trace = undefined;
    replay.hidden = true;
    status.textContent =
      "Inputs changed. Run the current project to record a trace.";
  }
  function time(entry) {
    return entry.time * (trace.header.profile.nanos_per_tick / 1_000_000);
  }
  function eventName(entry) {
    return [eventLabels[entry.kind] ?? entry.kind, entry.label]
      .filter(Boolean)
      .join(" · ");
  }
  function renderReplay() {
    if (!trace) return;
    const entry = trace.entries[cursor];
    position.value = String(cursor);
    step.disabled = cursor === trace.entries.length - 1;
    clock.textContent = `${time(entry).toLocaleString()} ms · Event ${cursor + 1} of ${trace.entries.length} · ${eventName(entry)}`;
    observation.replaceChildren(
      ...screen.observed(trace, snapshots[cursor]).flatMap(([label, value]) => {
        const term = document.createElement("dt");
        term.textContent = label;
        const description = document.createElement("dd");
        description.textContent = value;
        return [term, description];
      }),
    );
    events.replaceChildren();
    const start = Math.max(0, cursor - 3);
    const stop = Math.min(trace.entries.length, start + 9);
    for (let index = start; index < stop; index += 1) {
      const item = trace.entries[index];
      const row = events.insertRow();
      if (index === cursor) row.setAttribute("aria-current", "step");
      row.insertCell().textContent = time(item).toLocaleString();
      row.insertCell().textContent = eventName(item);
    }
  }
  function showResult(result) {
    const messages = result.diagnostics ?? [];
    diagnostics.replaceChildren(
      ...messages.map(({ code, message, resource }) => {
        const item = document.createElement("li");
        item.textContent = [resource, code, message]
          .filter(Boolean)
          .join(" · ");
        return item;
      }),
    );
    diagnostics.hidden = !messages.length;
    if (
      !result.trace ||
      result.trace.header.format !== "intersect.run.trace.v1" ||
      !result.trace.entries.length
    ) {
      status.textContent = "No simulation trace. Check the run diagnostics.";
      return;
    }
    trace = result.trace;
    let last;
    snapshots = trace.entries.map((entry) => {
      last = entry.observation ?? last;
      return last;
    });
    cursor = 0;
    position.max = String(trace.entries.length - 1);
    const summary = result.summary;
    status.textContent = [
      result.reason ?? summary?.reason ?? "Run complete",
      `${summary?.time_ms ?? 0} ms`,
      screen.summarised(summary),
    ]
      .filter(Boolean)
      .join(" · ");
    replay.hidden = false;
    renderReplay();
  }
  form.onsubmit = (event) => {
    event.preventDefault();
    if (worker || !form.reportValidity()) return;
    const documents = getDocuments();
    const texts = {};
    for (const { select } of choosers) {
      const chosen = documents.find((doc) => doc.uri === select.value);
      if (!chosen) return;
      texts[select.name] = chosen.text;
    }
    invalidate();
    status.textContent = "Running simulation…";
    try {
      const running = new Worker(screen.worker, { type: "module" });
      worker = running;
      const request = screen.request(texts, form);
      run.disabled = true;
      cancel.hidden = false;
      watchdog = setTimeout(() => {
        finish();
        status.textContent =
          "The simulation timed out. Simplify the inputs and try again.";
      }, 45_000);
      running.onmessage = ({ data }) => {
        if (worker !== running) return;
        if (data.type === "ready") running.postMessage(request);
        else if (data.type === "result") {
          finish();
          showResult(data.result ?? data.value);
        } else if (data.type === "error") {
          finish();
          status.textContent = data.message;
        }
      };
      running.onerror = (error) => {
        error.preventDefault();
        if (worker !== running) return;
        finish();
        status.textContent =
          error.message || "Could not load the simulation runtime.";
      };
    } catch (error) {
      finish();
      status.textContent =
        error instanceof Error ? error.message : String(error);
    }
  };
  form.onchange = () => {
    screen.changed?.(form);
    invalidate();
  };
  cancel.onclick = () => {
    finish();
    status.textContent = "Run cancelled.";
  };
  play.onclick = () => {
    if (playback) {
      pause();
      return;
    }
    if (!trace) return;
    if (step.disabled) cursor = 0;
    play.textContent = "Pause replay";
    renderReplay();
    playback = setInterval(() => {
      cursor += 1;
      renderReplay();
      if (step.disabled) pause();
    }, 450);
  };
  step.onclick = () => {
    pause();
    cursor += 1;
    renderReplay();
  };
  position.oninput = () => {
    pause();
    cursor = Number(position.value);
    renderReplay();
  };
  replay.querySelector("[data-download]").onclick = () => {
    if (!trace) return;
    const url = URL.createObjectURL(
      new Blob([JSON.stringify(trace, null, 2)], { type: "application/json" }),
    );
    const link = document.createElement("a");
    link.href = url;
    link.download = `${screen.id}.trace.json`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  };
  refresh();
  return {
    refresh,
    invalidate,
    dispose() {
      pause();
      finish();
      host.replaceChildren();
    },
  };
}
