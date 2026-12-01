import { copyFile, stat } from 'node:fs/promises';
import { resolve } from 'node:path';

const destination = resolve(process.argv[2] ?? 'dist');
if (!(await stat(resolve(destination, 'intersect_web.wasm'))).isFile()) {
  throw new Error('Build the Toolkit WASM before installing the Workbench widget.');
}
const modules = [
  'workbench-widget.js', 'client.js', 'language.worker.js',
  'function.worker.js', 'entry-selection.js', 'runtime.js',
  'prepared-draft-project.js', 'prepared-draft-session.js', 'query-pane.js',
];
await Promise.all(modules.map(name => copyFile(
  new URL('../src/' + name, import.meta.url), resolve(destination, name),
)));
