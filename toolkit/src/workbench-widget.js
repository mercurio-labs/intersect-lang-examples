import { LanguageClient } from './client.js';
import { createQueryPane } from './query-pane.js';

function sourcePosition(text, offset) {
  const before = new TextDecoder().decode(new TextEncoder().encode(text).slice(0, offset));
  const lines = before.split('\n');
  return { line: lines.length - 1, character: lines.at(-1).length };
}

export function mountLanguageTools(host, { getDocuments, openDocument }) {
  host.innerHTML = `<header class="project-tool-header"><div><h2>Language tools</h2>
    <p>Compile the project’s Rcore metamodel and Xtext grammar, then query its model files.</p></div>
    <button class="small-button" type="button" data-compile>Compile language</button></header>
    <div class="project-tool-inputs"><label>Metamodel<select data-metamodel></select></label>
    <label>Grammar<select data-grammar></select></label></div>
    <p class="project-tool-status" role="status" data-compile-status>Ready to compile.</p>
    <ul class="project-tool-diagnostics" data-compile-diagnostics hidden></ul>`;
  const compile = host.querySelector('[data-compile]');
  const metamodel = host.querySelector('[data-metamodel]');
  const grammar = host.querySelector('[data-grammar]');
  const status = host.querySelector('[data-compile-status]');
  const diagnostics = host.querySelector('[data-compile-diagnostics]');
  let client, compiled, generation = 0, busy = false, disposed = false;
  const opened = new Set();
  const pane = createQueryPane(() => client, id => {
    const element = compiled?.model.elements.find(value => value.id === id);
    const document = getDocuments().find(value => value.uri === element?.resource);
    if (document) openDocument(document.uri, {
      start: sourcePosition(document.text, element.start),
      end: sourcePosition(document.text, element.end),
    });
  }, { host, prefix: 'project-' });
  pane.panel.hidden = false;

  function updateInput(select, suffix, empty) {
    const previous = select.value;
    const hadSelection = select.selectedIndex !== -1;
    const files = getDocuments().filter(doc => doc.path.endsWith(suffix));
    const options = files.map(doc => new Option(doc.path, doc.uri));
    if (empty && (options.length || suffix === '.xtext')) options.push(new Option(empty, ''));
    select.replaceChildren(...options);
    if (hadSelection && options.some(option => option.value === previous)) select.value = previous;
  }
  function refresh() {
    updateInput(metamodel, '.rcore');
    updateInput(grammar, '.xtext', 'No grammar');
    compile.disabled = busy || !metamodel.value;
  }
  function invalidate() {
    generation += 1;
    compiled = undefined;
    pane.reset();
    diagnostics.replaceChildren();
    diagnostics.hidden = true;
    status.textContent = 'Project sources changed. Compile again to query them.';
    refresh();
  }
  function showDiagnostics(values) {
    diagnostics.replaceChildren(...values.map(diagnostic => {
      const item = document.createElement('li');
      const path = getDocuments().find(doc => doc.uri === diagnostic.source)?.path;
      item.textContent = [path, diagnostic.message ?? JSON.stringify(diagnostic)].filter(Boolean).join(' — ');
      return item;
    }));
    diagnostics.hidden = !values.length;
  }
  async function compileLanguage() {
    if (busy || !metamodel.value) return;
    const stamp = ++generation;
    const documents = getDocuments().map(({ path, uri, text }) => ({ path, uri, text }));
    const rcore = documents.find(doc => doc.uri === metamodel.value).text;
    const xtext = documents.find(doc => doc.uri === grammar.value)?.text ?? '';
    busy = true;
    compile.disabled = true;
    pane.reset();
    status.textContent = 'Compiling project sources…';
    showDiagnostics([]);
    try {
      if (!client) {
        client = new LanguageClient(() => {}, message => {
          client = undefined;
          opened.clear();
          pane.reset();
          status.textContent = message;
        });
        await client.request('initialize');
      }
      const model = documents.filter(doc => /\.(library|model)$/.test(doc.path));
      for (const uri of opened) {
        await client.request('textDocument/didClose', { textDocument: { uri } });
      }
      opened.clear();
      if (xtext) {
        for (const { uri, text } of model) {
          await client.request('textDocument/didOpen', { textDocument: { uri, text, version: 1 } });
          opened.add(uri);
        }
      }
      const result = await client.request('intersect/compileRcore', { rcore, xtext });
      if (disposed || stamp !== generation) return;
      if (!result.ok) {
        showDiagnostics(result.diagnostics ?? []);
        status.textContent = 'Language compilation failed.';
        return;
      }
      const state = await client.request('intersect/inspect');
      if (disposed || stamp !== generation) return;
      compiled = state.evaluation;
      showDiagnostics(compiled.diagnostics);
      pane.configure(result.package);
      pane.changed(compiled);
      status.textContent = compiled.diagnostics.length
        ? 'Language compiled. Fix the model diagnostics to run queries.'
        : `Language compiled. ${compiled.model.elements.length} model elements.`;
    } catch (error) {
      if (client?.disposed) {
        client = undefined;
        opened.clear();
      }
      if (!disposed && stamp === generation) status.textContent = error.message;
    } finally {
      busy = false;
      if (!disposed) refresh();
    }
  }
  compile.onclick = () => void compileLanguage();
  metamodel.onchange = grammar.onchange = invalidate;
  refresh();
  return {
    refresh, invalidate,
    dispose() { disposed = true; pane.dispose(); client?.dispose(); host.replaceChildren(); },
  };
}
